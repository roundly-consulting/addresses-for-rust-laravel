//! Test assertions for host applications (PHP `InteractsWithAddresses`).

use package_toolkit_for_rust_laravel::reference::ModelRef;

use crate::actions::group;
use crate::models::Address;
use crate::types;

/// Asserts that `owner` has a live address passing `matching`, read from the database.
///
/// # Panics
///
/// When it hasn't, or the query fails.
pub async fn assert_has_address(owner: &ModelRef, matching: impl Fn(&Address) -> bool) {
    let found = stored(owner).await.iter().any(matching);
    assert!(
        found,
        "Failed asserting that the model has a matching address ({}:{}).",
        owner.kind, owner.id
    );
}

/// Asserts that `owner` has a live primary address of `kind`, read from the database.
///
/// # Panics
///
/// When it hasn't, or the query fails.
pub async fn assert_primary_address(owner: &ModelRef, kind: impl AsRef<str>) {
    let kind = types::key(kind.as_ref());
    let found = stored(owner)
        .await
        .iter()
        .any(|address| address.is_primary && address.kind == kind);
    assert!(found, "Failed asserting that the model has a primary [{kind}] address.");
}

async fn stored(owner: &ModelRef) -> Vec<Address> {
    let owner_id = group::owner_id(owner).unwrap_or_else(|error| panic!("{error}"));
    Address::not_trashed()
        .filter(Address::addressable_type.eq(owner.kind.as_str()))
        .filter(Address::addressable_id.eq(owner_id))
        .get()
        .await
        .unwrap_or_else(|error| panic!("{error}"))
}
