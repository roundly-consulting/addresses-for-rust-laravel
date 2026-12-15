//! A test double for the package's API.

use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, MutexGuard, PoisonError};

use package_toolkit_for_rust_laravel::async_trait;
use package_toolkit_for_rust_laravel::reference::ModelRef;

use crate::actions::ResolveCountryName;
use crate::actions::group;
use crate::contract::AddressesApi;
use crate::data::AddressData;
use crate::error::AddressesError;
use crate::keys;
use crate::manager::AddressManager;
use crate::models::Address;

/// A test double (PHP `Addresses::fake()`): nothing is written. Added addresses live in memory
/// with negative ids, and the owner's reads answer from the stored rows with every add, update,
/// delete and primary change made through the fake applied on top, so `primary()` reports what
/// the real manager would after the same calls. Each call is recorded for the assertions.
/// Ownership is still enforced, and so is the refusal to promote a deleted address.
///
/// ```ignore
/// let fake = Arc::new(AddressesFake::default());
/// app.swap_as(fake.clone() as Arc<dyn AddressesApi>);
/// // … run the code under test …
/// fake.assert_added(Some(&company.address_owner()));
/// ```
#[derive(Debug, Default)]
pub struct AddressesFake {
    state: Mutex<State>,
}

#[derive(Debug, Default)]
struct State {
    added: Vec<Added>,
    updated: Vec<(Address, AddressData)>,
    deleted: Vec<Address>,
    promoted: Vec<(ModelRef, Address)>,
    restored: Vec<Address>,
    /// Stored addresses as the fake's updates left them, by key.
    replaced: HashMap<i64, Address>,
    /// The primary of each owner + type group the fake changed; `None` once it demoted or
    /// deleted it. Groups the fake never touched answer from the stored flags.
    primaries: HashMap<String, Option<i64>>,
    /// The group each deleted primary held, so a restore can take the slot back.
    deleted_primaries: HashMap<i64, String>,
    /// Addresses deleted for good: gone, as the real action leaves them.
    force_deleted: HashSet<i64>,
    /// Rows stored trashed that the fake restored: live in its reads, from `replaced`.
    revived: HashSet<i64>,
    next_id: i64,
}

#[derive(Debug, Clone)]
struct Added {
    owner: ModelRef,
    data: AddressData,
    address: Address,
}

fn group_of(address: &Address) -> String {
    format!(
        "{}:{}|{}",
        address.addressable_type, address.addressable_id, address.kind
    )
}

impl State {
    fn was_deleted(&self, id: i64) -> bool {
        self.deleted.iter().any(|deleted| deleted.id == id)
    }

    /// Drops the address from any group it is the fake's primary of, and returns that group.
    fn release(&mut self, id: i64) -> Option<String> {
        let mut released = None;
        for (group, primary) in &mut self.primaries {
            if *primary == Some(id) {
                *primary = None;
                released = Some(group.clone());
            }
        }
        released
    }

    /// Applies `address` to the copy the fake answers with.
    fn store(&mut self, address: &Address) {
        if let Some(added) = self.added.iter_mut().find(|added| added.address.id == address.id) {
            added.address = address.clone();
        } else if address.id > 0 {
            self.replaced.insert(address.id, address.clone());
        }
    }

    /// Sets each address's primary flag from the groups the fake changed.
    fn flag(&self, addresses: &mut [Address]) {
        for address in addresses {
            if let Some(primary) = self.primaries.get(&group_of(address)) {
                address.is_primary = *primary == Some(address.id);
            }
        }
    }
}

impl AddressesFake {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The address as the real promotion reads it: the stored row, trashed or not, under the
    /// type the fake's own update gave it. An address added through the fake is its own record.
    async fn stored(&self, address: &Address) -> Result<Address, AddressesError> {
        if self.state().force_deleted.contains(&address.id) {
            return Err(AddressesError::NotFound(address.id));
        }
        if let Some(added) = self.state().added.iter().find(|added| added.address.id == address.id) {
            return Ok(added.address.clone());
        }
        let row = if address.id > 0 {
            group::read(address.id, false).await?
        } else {
            None
        };
        let Some(mut row) = row else {
            return Ok(address.clone());
        };
        if let Some(updated) = self.state().replaced.get(&address.id) {
            row.kind.clone_from(&updated.kind);
        }
        Ok(row)
    }

    fn refuse_foreign(owner: &ModelRef, address: &Address, stored: &Address) -> Result<(), AddressesError> {
        if address.is_owned_by(owner) && stored.is_owned_by(owner) {
            Ok(())
        } else {
            Err(AddressesError::Ownership)
        }
    }

    fn refuse_trashed(&self, address: &Address, stored: &Address) -> Result<(), AddressesError> {
        let state = self.state();
        if (stored.is_trashed() && !state.revived.contains(&address.id)) || state.was_deleted(address.id) {
            Err(AddressesError::Trashed)
        } else {
            Ok(())
        }
    }

    /// The owner's stored addresses followed by those added through the fake, with the fake's
    /// updates, deletes and primary changes applied.
    async fn view(&self, owner: &ModelRef) -> Result<Vec<Address>, AddressesError> {
        let stored = AddressManager.all(owner).await?;
        let state = self.state();
        let revived: Vec<Address> = state
            .revived
            .iter()
            .filter(|id| !stored.iter().any(|address| address.id == **id))
            .filter_map(|id| state.replaced.get(id))
            .filter(|address| address.is_owned_by(owner))
            .cloned()
            .collect();
        let mut view: Vec<Address> = stored
            .into_iter()
            .map(|address| state.replaced.get(&address.id).cloned().unwrap_or(address))
            .chain(revived)
            .chain(
                state
                    .added
                    .iter()
                    .filter(|added| added.address.is_owned_by(owner))
                    .map(|added| added.address.clone()),
            )
            .filter(|address| !state.was_deleted(address.id))
            .collect();
        state.flag(&mut view);
        Ok(view)
    }

    /// Every address added through the fake, with its owner and data, in order.
    pub fn added(&self) -> Vec<(ModelRef, AddressData, Address)> {
        self.state()
            .added
            .iter()
            .map(|added| (added.owner.clone(), added.data.clone(), added.address.clone()))
            .collect()
    }

    /// Asserts that an address was added (to `to`, when given).
    ///
    /// # Panics
    ///
    /// When none was.
    #[track_caller]
    pub fn assert_added(&self, to: Option<&ModelRef>) {
        self.assert_added_where(to, |_| true);
    }

    /// Asserts that an address whose data passes `matching` was added (to `to`, when given).
    ///
    /// # Panics
    ///
    /// When none was.
    #[track_caller]
    pub fn assert_added_where(&self, to: Option<&ModelRef>, matching: impl Fn(&AddressData) -> bool) {
        let found = self
            .state()
            .added
            .iter()
            .any(|added| to.is_none_or(|owner| added.owner == *owner) && matching(&added.data));
        let target = to.map_or_else(String::new, |owner| format!(" to [{}:{}]", owner.kind, owner.id));
        assert!(found, "No matching address was added{target}.");
    }

    /// Asserts that nothing was added.
    ///
    /// # Panics
    ///
    /// When something was.
    #[track_caller]
    pub fn assert_nothing_added(&self) {
        assert!(self.state().added.is_empty(), "Unexpected addresses were added.");
    }

    /// Asserts that an address (this one, when given) was updated.
    ///
    /// # Panics
    ///
    /// When none was.
    #[track_caller]
    pub fn assert_updated(&self, address: Option<&Address>) {
        self.assert_updated_where(address, |_| true);
    }

    /// Asserts that an address (this one, when given) was updated with data passing `matching`.
    ///
    /// # Panics
    ///
    /// When none was.
    #[track_caller]
    pub fn assert_updated_where(&self, address: Option<&Address>, matching: impl Fn(&AddressData) -> bool) {
        let found = self
            .state()
            .updated
            .iter()
            .any(|(updated, data)| address.is_none_or(|address| updated.id == address.id) && matching(data));
        assert!(found, "No matching address was updated.");
    }

    /// Asserts that nothing was updated.
    ///
    /// # Panics
    ///
    /// When something was.
    #[track_caller]
    pub fn assert_nothing_updated(&self) {
        assert!(self.state().updated.is_empty(), "Unexpected addresses were updated.");
    }

    /// Asserts that an address (this one, when given) was deleted.
    ///
    /// # Panics
    ///
    /// When none was.
    #[track_caller]
    pub fn assert_deleted(&self, address: Option<&Address>) {
        let found = self
            .state()
            .deleted
            .iter()
            .any(|deleted| address.is_none_or(|address| deleted.id == address.id));
        assert!(found, "No matching address was deleted.");
    }

    /// Asserts that nothing was deleted.
    ///
    /// # Panics
    ///
    /// When something was.
    #[track_caller]
    pub fn assert_nothing_deleted(&self) {
        assert!(self.state().deleted.is_empty(), "Unexpected addresses were deleted.");
    }

    /// Asserts that an address (this one, when given) was set as primary.
    ///
    /// # Panics
    ///
    /// When none was.
    #[track_caller]
    pub fn assert_primary_set(&self, address: Option<&Address>) {
        let found = self
            .state()
            .promoted
            .iter()
            .any(|(_, promoted)| address.is_none_or(|address| promoted.id == address.id));
        assert!(found, "No matching address was set as primary.");
    }

    /// Asserts that no address was set as primary.
    ///
    /// # Panics
    ///
    /// When one was.
    #[track_caller]
    pub fn assert_nothing_primary_set(&self) {
        assert!(
            self.state().promoted.is_empty(),
            "Unexpected primary addresses were set."
        );
    }

    /// Asserts that an address (this one, when given) was restored.
    ///
    /// # Panics
    ///
    /// When none was.
    #[track_caller]
    pub fn assert_restored(&self, address: Option<&Address>) {
        let found = self
            .state()
            .restored
            .iter()
            .any(|restored| address.is_none_or(|address| restored.id == address.id));
        assert!(found, "No matching address was restored.");
    }
}

/// An unsaved address in the fake's memory.
fn unsaved(id: i64, owner: &ModelRef, owner_id: crate::keys::OwnerId, data: &AddressData) -> Address {
    Address {
        id,
        addressable_type: owner.kind.clone(),
        addressable_id: owner_id,
        is_primary: data.is_primary,
        kind: data.kind.clone().unwrap_or_default(),
        name: data.name.clone(),
        city: Some(data.city.clone()),
        street: Some(data.street.clone()),
        postal_code: Some(data.postal_code.clone()),
        country_iso: Some(data.country_iso.clone()),
        meta: data.meta.clone(),
        created_at: None,
        updated_at: None,
        deleted_at: None,
        __connection: laravel::model::__Connection::default(),
    }
}

/// `address` with `data` written over it.
fn written(address: &Address, data: &AddressData) -> Address {
    Address {
        is_primary: data.is_primary,
        kind: data.kind.clone().unwrap_or_default(),
        name: data.name.clone(),
        city: Some(data.city.clone()),
        street: Some(data.street.clone()),
        postal_code: Some(data.postal_code.clone()),
        country_iso: Some(data.country_iso.clone()),
        meta: data.meta.clone(),
        ..address.clone()
    }
}

#[async_trait]
impl AddressesApi for AddressesFake {
    async fn add(&self, owner: &ModelRef, data: AddressData) -> Result<Address, AddressesError> {
        let data = data.validated()?;
        let owner_id = group::owner_id(owner)?;
        let mut state = self.state();
        state.next_id -= 1;
        let address = unsaved(state.next_id, owner, owner_id, &data);
        if data.is_primary {
            state.primaries.insert(group_of(&address), Some(address.id));
        }
        state.added.push(Added {
            owner: owner.clone(),
            data,
            address: address.clone(),
        });
        Ok(address)
    }

    async fn update(&self, address: &Address, data: AddressData) -> Result<Address, AddressesError> {
        let data = data.validated()?;
        if data.is_primary {
            let stored = self.stored(address).await?;
            self.refuse_trashed(address, &stored)?;
        }
        let updated = written(address, &data);
        let mut state = self.state();
        state.updated.push((address.clone(), data.clone()));
        let _ = state.release(address.id);
        state.store(&updated);
        if data.is_primary {
            state.primaries.insert(group_of(&updated), Some(updated.id));
        }
        Ok(updated)
    }

    async fn update_for(
        &self,
        owner: &ModelRef,
        address: &Address,
        data: AddressData,
    ) -> Result<Address, AddressesError> {
        let stored = self.stored(address).await?;
        Self::refuse_foreign(owner, address, &stored)?;
        self.update(address, data).await
    }

    async fn delete(&self, address: &Address) -> Result<(), AddressesError> {
        let mut state = self.state();
        if state.force_deleted.contains(&address.id) {
            return Err(AddressesError::NotFound(address.id));
        }
        state.deleted.push(address.clone());
        if let Some(group) = state.release(address.id) {
            state.deleted_primaries.insert(address.id, group);
        }
        Ok(())
    }

    async fn delete_for(&self, owner: &ModelRef, address: &Address) -> Result<(), AddressesError> {
        let stored = self.stored(address).await?;
        Self::refuse_foreign(owner, address, &stored)?;
        self.delete(address).await
    }

    async fn set_primary(&self, owner: &ModelRef, address: &Address) -> Result<Address, AddressesError> {
        let stored = self.stored(address).await?;
        Self::refuse_foreign(owner, address, &stored)?;
        self.refuse_trashed(address, &stored)?;
        let mut state = self.state();
        // The fake's own update of a stored row is what the real promotion would find.
        let current = state
            .replaced
            .get(&stored.id)
            .cloned()
            .unwrap_or_else(|| stored.clone());
        let promoted = Address {
            is_primary: true,
            ..current
        };
        state.primaries.insert(group_of(&stored), Some(address.id));
        state.store(&promoted);
        state.promoted.push((owner.clone(), promoted.clone()));
        Ok(promoted)
    }

    /// Undoes a delete made through the fake (or of a row stored trashed): `false` for a live
    /// address, as the real action answers. A deleted primary takes its slot back while no other
    /// address took it, and comes back plain otherwise. A row stored trashed shows up in the
    /// fake's reads from then on. An address deleted for good is [`AddressesError::NotFound`].
    async fn restore(&self, address: &Address) -> Result<bool, AddressesError> {
        let stored = self.stored(address).await?;
        let trashed_in_store = {
            let state = self.state();
            stored.is_trashed() && !state.was_deleted(address.id) && !state.revived.contains(&address.id)
        };
        // The real restore yields the slot to a live primary of the group.
        let taken = if trashed_in_store && stored.is_primary {
            let owner = ModelRef::new(stored.addressable_type.clone(), keys::to_ref(&stored.addressable_id));
            self.view(&owner)
                .await?
                .iter()
                .any(|other| other.id != stored.id && other.kind == stored.kind && other.is_primary)
        } else {
            false
        };
        let mut state = self.state();
        if !state.was_deleted(address.id) && !trashed_in_store {
            return Ok(false);
        }
        state.restored.push(address.clone());
        state.deleted.retain(|deleted| deleted.id != address.id);
        if let Some(group) = state.deleted_primaries.remove(&address.id) {
            let slot = state.primaries.entry(group).or_insert(None);
            if slot.is_none() {
                *slot = Some(address.id);
            }
        }
        if trashed_in_store {
            let revived = Address {
                deleted_at: None,
                is_primary: stored.is_primary && !taken,
                ..stored.clone()
            };
            if revived.is_primary {
                state.primaries.insert(group_of(&revived), Some(revived.id));
            }
            state.revived.insert(address.id);
            state.store(&revived);
        }
        Ok(true)
    }

    /// Deletes the address for good: recorded as a delete, and gone from then on (a restore or a
    /// second force delete is [`AddressesError::NotFound`]).
    async fn force_delete(&self, address: &Address) -> Result<(), AddressesError> {
        let _ = self.stored(address).await?;
        self.delete(address).await?;
        self.state().force_deleted.insert(address.id);
        Ok(())
    }

    async fn primary(&self, owner: &ModelRef, kind: Option<&str>) -> Result<Option<Address>, AddressesError> {
        let kind = kind.map(crate::types::key);
        Ok(self
            .view(owner)
            .await?
            .into_iter()
            .find(|address| address.is_primary && kind.as_ref().is_none_or(|kind| address.kind == *kind)))
    }

    async fn of_type(&self, owner: &ModelRef, kind: &str) -> Result<Vec<Address>, AddressesError> {
        let kind = crate::types::key(kind);
        Ok(self
            .view(owner)
            .await?
            .into_iter()
            .filter(|address| address.kind == kind)
            .collect())
    }

    async fn all(&self, owner: &ModelRef) -> Result<Vec<Address>, AddressesError> {
        self.view(owner).await
    }

    async fn country_name(&self, iso: &str) -> String {
        ResolveCountryName::new().execute(iso).await
    }
}
