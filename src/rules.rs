//! Validation helpers (the PHP `ValidAddressType` rule).

use package_toolkit_for_rust_laravel::translation;

/// Passes a configured type (trimmed, case-insensitive), so a form refuses exactly what the
/// package would; otherwise the translated `addresses::validation.type` message for
/// `attribute`.
///
/// ```ignore
/// if let Err(message) = valid_address_type("type", &input.kind) { /* … */ }
/// ```
///
/// # Errors
///
/// The message when the type isn't configured.
pub fn valid_address_type(attribute: &str, value: &str) -> Result<(), String> {
    if crate::types::allows(value) {
        return Ok(());
    }
    let key = format!("{}::validation.type", crate::NAMESPACE);
    Err(translation::trans_with(&key, &[("attribute", attribute)]))
}
