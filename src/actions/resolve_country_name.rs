use crate::types::php_trim;

/// The country's name from the bound [`CountryResolver`](crate::CountryResolver), falling back
/// to the normalised ISO code when none is bound or it doesn't know the code.
#[derive(Debug, Clone, Copy, Default)]
pub struct ResolveCountryName;

impl ResolveCountryName {
    /// The action.
    pub fn new() -> Self {
        Self
    }

    /// The name of `iso` (trimmed, upper-cased).
    pub async fn execute(&self, iso: &str) -> String {
        let iso = php_trim(iso).to_ascii_uppercase();
        match crate::country::resolver().await {
            Some(resolver) => resolver.name(&iso).await.unwrap_or(iso),
            None => iso,
        }
    }
}
