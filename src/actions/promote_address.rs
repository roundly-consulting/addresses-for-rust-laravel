use package_toolkit_for_rust_laravel::reference::ModelRef;

use super::group;
use crate::error::AddressesError;
use crate::models::Address;

/// Makes an address the one primary of its owner + type group, demoting the rest, in one
/// transaction under a lock on the group: a failure half-way leaves the old primary in place
/// and two concurrent promotions can't both win. The stored row is the source of truth: its
/// owner, type and trash state are read under the lock, never taken from a caller's copy.
///
/// It dispatches nothing: the calling action does, once its own transaction committed.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct PromoteAddress;

impl PromoteAddress {
    /// Whether the address became primary (`false` when it already was).
    pub(crate) async fn execute(self, id: i64, owner: Option<&ModelRef>) -> Result<bool, AddressesError> {
        match self.attempt(id, owner).await {
            // A racing promotion committed a primary our lock could not see (on PostgreSQL: a row
            // inserted after this transaction's snapshot), and the one-primary index refused
            // ours. The winner is visible now, so a second pass demotes it.
            Err(error) if error.is_unique_violation() => self.attempt(id, owner).await,
            result => result,
        }
    }

    async fn attempt(self, id: i64, owner: Option<&ModelRef>) -> Result<bool, AddressesError> {
        group::transaction(async || {
            let stored = group::read(id, false).await?.ok_or(AddressesError::NotFound(id))?;
            refuse_foreign(&stored, owner)?;
            // A row moved to another group meanwhile is read again, and may belong to someone
            // else by now.
            let (stored, locked) = group::lock_with(stored).await?;
            refuse_foreign(&stored, owner)?;
            let current = locked
                .iter()
                .find(|row| row.id == stored.id)
                .ok_or(AddressesError::NotFound(id))?;
            if current.is_trashed() {
                return Err(AddressesError::Trashed);
            }
            // Deleted primaries are demoted too: one superseded here comes back plain on restore.
            group::of(&stored)
                .filter(Address::id.ne(stored.id))
                .filter(Address::is_primary.eq(true))
                .update()
                .is_primary(false)
                .await?;
            if current.is_primary {
                return Ok(false);
            }
            Address::query()
                .filter(Address::id.eq(stored.id))
                .update()
                .is_primary(true)
                .await?;
            Ok(true)
        })
        .await
    }
}

fn refuse_foreign(stored: &Address, owner: Option<&ModelRef>) -> Result<(), AddressesError> {
    match owner {
        Some(owner) if !stored.is_owned_by(owner) => Err(AddressesError::Ownership),
        _ => Ok(()),
    }
}
