//! The addresses that share one primary: one owner, one stored type, trashed rows included, so
//! a promotion demotes a deleted primary too and it can only come back as a plain address.
//! Always built from the stored row, never a caller's copy.

use laravel::db::Builder;

use crate::error::AddressesError;
use crate::models::Address;

/// The group of a stored row.
pub(crate) fn of(stored: &Address) -> Builder<Address> {
    Address::query()
        .filter(Address::addressable_type.eq(stored.addressable_type.as_str()))
        .filter(Address::addressable_id.eq(stored.addressable_id))
        .filter(Address::kind.eq(stored.kind.as_str()))
}

/// Locks the whole group in key order, so concurrent promotions and restores queue up behind
/// one another instead of deadlocking.
async fn lock(stored: &Address) -> Result<Vec<Address>, AddressesError> {
    Ok(of(stored).order_by(Address::id).lock_for_update().get().await?)
}

/// The stored row read again, trashed or not.
pub(crate) async fn read(id: i64, locked: bool) -> Result<Option<Address>, AddressesError> {
    let query = Address::query().filter(Address::id.eq(id));
    let query = if locked { query.lock_for_update() } else { query };
    Ok(query.first().await?)
}

/// Locks the group of a row read without a lock, and returns the row as it stands with the
/// group it is in. A write committed between the unlocked read and the lock can move the row
/// to another group (a new type or owner); then it is read again under its own lock, which
/// pins its group, and that group is locked instead. A row gone by then comes back with the
/// group it left, so the caller finds it missing there.
pub(crate) async fn lock_with(stored: Address) -> Result<(Address, Vec<Address>), AddressesError> {
    let group = lock(&stored).await?;
    if group.iter().any(|row| row.id == stored.id) {
        return Ok((stored, group));
    }
    match read(stored.id, true).await? {
        Some(moved) => {
            let group = lock(&moved).await?;
            Ok((moved, group))
        }
        None => Ok((stored, group)),
    }
}

/// Runs `work` in a transaction (a savepoint when one is open), three attempts on a deadlock.
pub(crate) async fn transaction<T, F>(work: F) -> Result<T, AddressesError>
where
    F: AsyncFnOnce() -> Result<T, AddressesError> + Clone,
{
    laravel::db::transaction_with_attempts(3, async move |_tx| work().await.map_err(AddressesError::into_framework))
        .await
        .map_err(AddressesError::lift)
}

/// The owner's integer key.
pub(crate) fn owner_id(
    owner: &package_toolkit_for_rust_laravel::reference::ModelRef,
) -> Result<crate::keys::OwnerId, AddressesError> {
    crate::models::owner_key(owner)
        .ok_or_else(|| AddressesError::UnsupportedKey(format!("{} #{}", owner.kind, owner.id)))
}

#[cfg(test)]
mod tests {
    use std::sync::LazyLock;
    use std::sync::atomic::{AtomicU32, Ordering};

    use laravel::config::database::ConnectionConfig;
    use laravel::db;
    use laravel::testing::prelude::*;

    use super::transaction;
    use crate::error::AddressesError;

    /// A database file both connections share; no busy wait, so a lock fails at once.
    static DATABASE: LazyLock<String> = LazyLock::new(|| {
        let path = std::env::temp_dir().join(format!("addresses-retry-{}.sqlite", std::process::id()));
        let _ = std::fs::remove_file(&path);
        format!("sqlite://{}?mode=rwc&busy_timeout=0", path.display())
    });

    fn app() -> Application {
        testing_for_rust_laravel::app::configure(env!("CARGO_MANIFEST_DIR"), crate::AddressesServiceProvider)
            .with_envs([
                ("DB_CONNECTION", "sqlite".to_owned()),
                ("DATABASE_URL", DATABASE.clone()),
            ])
            .create()
    }

    /// A deadlock (here SQLite's `BUSY`, the same retryable class) inside the work is retried
    /// three times, as PHP's `transaction(…, 3)` does. SQLite transactions begin `IMMEDIATE`
    /// (Laravel Rust 0.4), so the work holds the write lock and a second connection's write inside
    /// it is the one that meets `BUSY`.
    #[laravel::test(app = app)]
    async fn a_retryable_failure_runs_the_work_three_times(app: Application) -> laravel::Result<()> {
        let _ = &app;
        let other = db::manager().connect(ConnectionConfig::new(DATABASE.clone()))?;
        db::query!(other, "create table if not exists probes (owner text)")
            .statement()
            .await?;

        let runs = AtomicU32::new(0);
        let outcome = transaction(async || {
            runs.fetch_add(1, Ordering::SeqCst);
            db::query!(other, "insert into probes (owner) values ('other')")
                .insert()
                .await?;
            Ok::<_, AddressesError>(())
        })
        .await;

        assert!(
            matches!(&outcome, Err(AddressesError::Framework(error)) if error.to_string().contains("database is locked")),
            "{outcome:?}"
        );
        assert_eq!(runs.load(Ordering::SeqCst), 3);
        Ok(())
    }
}
