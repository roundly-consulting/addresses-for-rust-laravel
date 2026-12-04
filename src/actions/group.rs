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
    laravel::db::transaction_with_attempts(3, async move |_tx| work().await.map_err(laravel::Error::from))
        .await
        .map_err(AddressesError::lift)
}

/// The owner's integer key.
pub(crate) fn owner_id(owner: &package_toolkit_for_rust_laravel::reference::ModelRef) -> Result<i64, AddressesError> {
    owner
        .id
        .to_string()
        .parse()
        .map_err(|_| AddressesError::UnsupportedKey(format!("{} #{}", owner.kind, owner.id)))
}
