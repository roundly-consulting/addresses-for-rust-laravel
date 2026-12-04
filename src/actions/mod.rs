//! The package's use cases. The manager calls them; call them directly when you need one
//! without the container.

mod create_address;
mod delete_address;
mod force_delete_address;
pub(crate) mod group;
mod list_addresses;
mod promote_address;
mod resolve_country_name;
mod restore_address;
mod set_primary_address;
mod update_address;

pub use create_address::CreateAddress;
pub use delete_address::DeleteAddress;
pub use force_delete_address::ForceDeleteAddress;
pub use list_addresses::ListAddresses;
pub use resolve_country_name::ResolveCountryName;
pub use restore_address::RestoreAddress;
pub use set_primary_address::SetPrimaryAddress;
pub use update_address::UpdateAddress;
