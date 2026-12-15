use laravel::event;
use laravel::model::update;

use super::group;
use crate::error::AddressesError;
use crate::events::PrimaryAddressChanged;
use crate::models::Address;

/// Restores a trashed address (PHP's `$address->restore()`).
///
/// Deleting the primary keeps its flag, so a restore undoes the delete while the owner + type
/// group has no other live primary. When one holds the slot by now, the address comes back
/// plain: a promotion already demoted it, or a primary was written past the promotion and the
/// restore yields to it. The flag is read from the stored row under a lock on the group; on
/// PostgreSQL and SQLite a racing primary that lock could not see is refused by the
/// one-primary index, and the restore runs again against it. A restore that brings the address
/// back as the primary dispatches `PrimaryAddressChanged`.
#[derive(Debug, Clone, Copy, Default)]
pub struct RestoreAddress;

impl RestoreAddress {
    /// The action.
    pub fn new() -> Self {
        Self
    }

    /// Restores `address`; `false` when it wasn't trashed (nothing is written).
    ///
    /// # Errors
    ///
    /// [`AddressesError::NotFound`] when the row is gone.
    pub async fn execute(&self, address: &Address) -> Result<bool, AddressesError> {
        let restored = match Self::attempt(address.id).await {
            Err(error) if error.is_unique_violation() => Self::attempt(address.id).await,
            result => result,
        }?;
        let Some(restored) = restored else {
            return Ok(false);
        };
        if restored.is_primary {
            event::dispatch(PrimaryAddressChanged { address: restored }).await?;
        }
        Ok(true)
    }

    async fn attempt(id: i64) -> Result<Option<Address>, AddressesError> {
        group::transaction(async || {
            let stored = group::read(id, false).await?.ok_or(AddressesError::NotFound(id))?;
            if !stored.is_trashed() {
                return Ok(None);
            }
            // Read again under a lock, so a concurrent restore (or a restore + promotion) that
            // committed after the unlocked read is seen: the row is live by then, or gone.
            let plain = if stored.is_primary {
                None
            } else {
                Some(group::read(id, true).await?.ok_or(AddressesError::NotFound(id))?)
            };
            let (current, primary) = match plain {
                Some(current) if !current.is_primary => (current, false),
                _ => {
                    let (stored, locked) = group::lock_with(stored).await?;
                    let current = locked
                        .iter()
                        .find(|row| row.id == stored.id)
                        .cloned()
                        .ok_or(AddressesError::NotFound(id))?;
                    let taken = locked
                        .iter()
                        .any(|row| row.id != current.id && row.is_primary && !row.is_trashed());
                    let primary = current.is_primary && !taken;
                    (current, primary)
                }
            };
            if !current.is_trashed() {
                return Ok(None);
            }
            let mut current = current;
            update!(current {
                deleted_at: None,
                is_primary: primary,
            })
            .await?;
            Ok(Some(current))
        })
        .await
    }
}
