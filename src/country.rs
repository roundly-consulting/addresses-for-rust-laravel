//! Country codes and the host's optional country resolver.

use package_toolkit_for_rust_laravel::async_trait;
use serde::{Deserialize, Serialize};

use crate::data::AddressData;
use crate::error::AddressesError;
use crate::types::php_trim;

/// Trims, upper-cases and shape-checks a country code: two or three letters, the shape of
/// ISO 3166-1 alpha-2/alpha-3. Pure string logic: no country list is bundled, so `XX` passes,
/// and alpha-3 is never mapped onto alpha-2 (`SVK` stays `SVK`).
///
/// # Errors
///
/// [`AddressesError::InvalidCountry`] when it isn't two or three letters.
pub fn normalise(country: &str) -> Result<String, AddressesError> {
    let normalised = php_trim(country).to_ascii_uppercase();
    if (2..=3).contains(&normalised.len()) && normalised.bytes().all(|byte| byte.is_ascii_uppercase()) {
        Ok(normalised)
    } else {
        Err(AddressesError::InvalidCountry(country.to_owned()))
    }
}

/// A geocoded point.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Coordinates {
    /// The latitude.
    pub latitude: f64,
    /// The longitude.
    pub longitude: f64,
}

/// The host's resolver for country names and coordinates. The package bundles none and makes
/// no network calls; bind yours after the providers ran:
///
/// ```ignore
/// Application::configure().with_services(|app| {
///     app.instance_as(Arc::new(MyCountries) as Arc<dyn CountryResolver>);
/// });
/// ```
#[async_trait]
pub trait CountryResolver: Send + Sync {
    /// The human-readable country name for an ISO code, or `None` when unknown.
    async fn name(&self, iso: &str) -> Option<String>;

    /// Geocodes the address, or `None` when it can't be resolved.
    async fn coordinates(&self, data: &AddressData) -> Option<Coordinates>;
}

/// The bound resolver, when the application bound one.
pub(crate) async fn resolver() -> Option<laravel::container::Inject<dyn CountryResolver>> {
    package_toolkit_for_rust_laravel::app::resolve::<dyn CountryResolver>()
        .await
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalises_two_and_three_letter_codes() {
        assert_eq!(normalise(" sk ").ok().as_deref(), Some("SK"));
        assert_eq!(normalise("svk").ok().as_deref(), Some("SVK"));
        assert!(normalise("S").is_err());
        assert!(normalise("SLOV").is_err());
        assert!(normalise("S1").is_err());
        assert!(normalise("ŠK").is_err());
    }

    #[tokio::test]
    async fn no_resolver_outside_an_application() {
        assert!(resolver().await.is_none());
    }
}
