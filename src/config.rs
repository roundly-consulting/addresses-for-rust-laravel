//! The package settings (`ADDRESSES_*`), the PHP twin's `config/addresses.php`.

use std::fmt;
use std::str::FromStr;

use laravel::config::Section;
use laravel::context::Context;

use crate::error::AddressesError;
use crate::types::{self, AddressType};

/// The package's settings, read from the environment.
///
/// Hosts may also change them in code with `config.section_mut::<AddressesConfig>()`, for
/// example to give the configured types their labels:
///
/// ```ignore
/// config.section_mut::<AddressesConfig>().types = TypeList::builtin().with("registered", Some("Registered office"));
/// ```
#[derive(Clone, Debug, Section)]
pub struct AddressesConfig {
    /// Run the package migration (`ADDRESSES_RUN_MIGRATIONS`); off when the host copies it.
    #[env("ADDRESSES_RUN_MIGRATIONS", default = true)]
    pub run_migrations: bool,

    /// The owners' key type (`ADDRESSES_KEY_TYPE`): `bigint`, `uuid` or `ulid`. It must be the
    /// type this build stores: `uuid` and `ulid` need the `uuid-keys` / `ulid-keys` feature.
    #[env("ADDRESSES_KEY_TYPE", default = "bigint")]
    pub key_type: String,

    /// The address types the application allows (`ADDRESSES_TYPES`): comma-separated keys, each
    /// optionally labelled as `key=Label` (`default,billing,postal=Postal address`). Blank means
    /// the six [`AddressType`] values.
    #[env("ADDRESSES_TYPES", default = "")]
    pub types: TypeList,

    /// The type an address gets when its creator names none (`ADDRESSES_DEFAULT_TYPE`); blank
    /// means `default`. It must be one of [`types`](Self::types).
    #[env("ADDRESSES_DEFAULT_TYPE", default = "default")]
    pub default_type: String,

    /// Trim, upper-case and shape-check country codes on the way in
    /// (`ADDRESSES_NORMALISE_COUNTRY`). Off: codes are stored as given (trimmed).
    #[env("ADDRESSES_NORMALISE_COUNTRY", default = true)]
    pub normalise_country: bool,
}

impl AddressesConfig {
    /// The running application's settings; the defaults outside one (a plain `#[test]`, a task
    /// spawned without the context) or before the provider registered them.
    #[must_use]
    pub fn current() -> Self {
        Context::current()
            .and_then(|_| laravel::config().get::<Self>().cloned())
            .unwrap_or_default()
    }

    /// Checks what the environment parser can't: the key type, every configured type key and
    /// the default type.
    ///
    /// # Errors
    ///
    /// [`AddressesError::InvalidConfiguration`] naming the setting.
    pub fn validate(&self) -> Result<(), AddressesError> {
        if self.key_type != crate::keys::key_type() {
            return Err(AddressesError::InvalidConfiguration(format!(
                "[ADDRESSES_KEY_TYPE] must be \"{}\", the type this build stores (enable the `uuid-keys` or `ulid-keys` feature for another), [{}] given.",
                crate::keys::key_type(),
                self.key_type
            )));
        }
        for (key, _) in self.types.entries() {
            if !types::is_valid_key(key) {
                return Err(AddressesError::InvalidConfiguration(format!(
                    "[ADDRESSES_TYPES] holds [{key}], which is not a type key: lowercase letters, digits, \"-\" and \"_\", at most 255 characters."
                )));
            }
        }
        self.resolved_default_type()?;
        Ok(())
    }

    /// The default type's key: `ADDRESSES_DEFAULT_TYPE`, `default` when blank.
    ///
    /// # Errors
    ///
    /// [`AddressesError::InvalidType`] when it isn't one of the configured types.
    pub fn resolved_default_type(&self) -> Result<String, AddressesError> {
        let configured = types::php_trim(&self.default_type);
        let configured = if configured.is_empty() {
            AddressType::Default.as_str()
        } else {
            configured
        };
        types::resolve_in(&self.types, configured)
    }
}

/// The configured address types, in order, each with an optional label.
///
/// Parsed from `key` / `key=Label` entries separated by commas; keys are trimmed and
/// lower-cased, a blank label is no label, and a repeated key keeps its first position and
/// takes the last label (as a PHP array would). An empty list means the six [`AddressType`]
/// values.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TypeList {
    entries: Vec<(String, Option<String>)>,
}

impl TypeList {
    /// No types: reads as the six built-in ones.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The six [`AddressType`] values, unlabelled.
    #[must_use]
    pub fn builtin() -> Self {
        AddressType::ALL
            .iter()
            .fold(Self::new(), |list, kind| list.with(kind.as_str(), None::<String>))
    }

    /// Adds `key` (normalised) with an optional label; a repeated key updates its label.
    #[must_use]
    pub fn with(mut self, key: impl AsRef<str>, label: Option<impl Into<String>>) -> Self {
        let key = types::key(key.as_ref());
        let label = label.map(Into::into).filter(|label| !types::php_trim(label).is_empty());
        if let Some(entry) = self.entries.iter_mut().find(|(existing, _)| *existing == key) {
            entry.1 = label;
        } else {
            self.entries.push((key, label));
        }
        self
    }

    /// The configured entries, in order: the six built-in types when none are listed.
    pub fn entries(&self) -> Vec<(&str, Option<&str>)> {
        if self.entries.is_empty() {
            return AddressType::ALL.iter().map(|kind| (kind.as_str(), None)).collect();
        }
        self.entries
            .iter()
            .map(|(key, label)| (key.as_str(), label.as_deref()))
            .collect()
    }
}

impl FromStr for TypeList {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let mut list = Self::new();
        for entry in value.split(',') {
            let (key, label) = match entry.split_once('=') {
                Some((key, label)) => (key, Some(label)),
                None => (entry, None),
            };
            let key = types::key(key);
            if key.is_empty() {
                if label.is_some() {
                    return Err(format!("[ADDRESSES_TYPES] has an entry without a key: [{entry}]."));
                }
                continue;
            }
            if !types::is_valid_key(&key) {
                return Err(format!(
                    "[ADDRESSES_TYPES] holds [{key}], which is not a type key: lowercase letters, digits, \"-\" and \"_\", at most 255 characters."
                ));
            }
            list = list.with(key, label.map(|label| types::php_trim(label).to_owned()));
        }
        Ok(list)
    }
}

impl From<&str> for TypeList {
    /// # Panics
    ///
    /// Panics on a malformed list: only compile-time defaults come through here.
    fn from(value: &str) -> Self {
        match value.parse() {
            Ok(list) => list,
            Err(error) => panic!("{error}"),
        }
    }
}

impl fmt::Display for TypeList {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let rendered: Vec<String> = self
            .entries
            .iter()
            .map(|(key, label)| match label {
                Some(label) => format!("{key}={label}"),
                None => key.clone(),
            })
            .collect();
        formatter.write_str(&rendered.join(","))
    }
}
