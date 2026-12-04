//! Address types: the six built-in ones and the application's own (`ADDRESSES_TYPES`).
//!
//! A type is a lowercase key of letters, digits, `-` and `_`, at most 255 characters (the `type`
//! column). Input is trimmed and lower-cased before it is checked, so `" Billing "` is
//! `billing`. The configured list is the whole allow-list: a built-in type left out of it is
//! refused like any unknown one. Reads are never checked, so rows of a type since removed stay
//! readable.

use std::fmt;

use package_toolkit_for_rust_laravel::translation;
use serde::{Deserialize, Serialize};

use crate::config::{AddressesConfig, TypeList};
use crate::error::AddressesError;

/// The built-in kinds of address, stored as their lowercase key.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AddressType {
    /// `default`
    Default,
    /// `billing`
    Billing,
    /// `shipping`
    Shipping,
    /// `home`
    Home,
    /// `work`
    Work,
    /// `office`
    Office,
}

impl AddressType {
    /// Every built-in type, in the PHP twin's order.
    pub const ALL: [Self; 6] = [
        Self::Default,
        Self::Billing,
        Self::Shipping,
        Self::Home,
        Self::Work,
        Self::Office,
    ];

    /// The stored key.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::Billing => "billing",
            Self::Shipping => "shipping",
            Self::Home => "home",
            Self::Work => "work",
            Self::Office => "office",
        }
    }

    /// The built-in type with this key (normalised), if it is one.
    pub fn from_key(key: &str) -> Option<Self> {
        let key = self::key(key);
        Self::ALL.into_iter().find(|kind| kind.as_str() == key)
    }

    /// The display label: configured, else translated (`addresses::types.<key>`).
    pub fn label(self) -> String {
        label(self.as_str())
    }
}

impl AsRef<str> for AddressType {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl fmt::Display for AddressType {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// PHP's `trim()`: spaces, tabs, line breaks, NUL and vertical tabs at both ends.
pub(crate) fn php_trim(value: &str) -> &str {
    value.trim_matches([' ', '\t', '\n', '\r', '\0', '\x0B'])
}

/// The stored key of a type, normalised (trimmed, lower-cased) but not checked.
pub fn key(kind: &str) -> String {
    php_trim(kind).to_ascii_lowercase()
}

/// Whether `key` has the shape of a type key: 1–255 lowercase letters, digits, `-` and `_`.
pub fn is_valid_key(key: &str) -> bool {
    (1..=255).contains(&key.len())
        && key
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-' || byte == b'_')
}

/// The configured type keys, in order.
pub fn keys() -> Vec<String> {
    AddressesConfig::current()
        .types
        .entries()
        .into_iter()
        .map(|(key, _)| key.to_owned())
        .collect()
}

/// Whether the type is configured.
pub fn allows(kind: &str) -> bool {
    allows_in(&AddressesConfig::current().types, kind)
}

fn allows_in(list: &TypeList, kind: &str) -> bool {
    let key = key(kind);
    list.entries().iter().any(|(configured, _)| *configured == key)
}

/// The configured type's key.
///
/// # Errors
///
/// [`AddressesError::InvalidType`] when the type isn't configured.
pub fn resolve(kind: &str) -> Result<String, AddressesError> {
    resolve_in(&AddressesConfig::current().types, kind)
}

pub(crate) fn resolve_in(list: &TypeList, kind: &str) -> Result<String, AddressesError> {
    let key = key(kind);
    if allows_in(list, &key) {
        Ok(key)
    } else {
        Err(AddressesError::InvalidType(key))
    }
}

/// The type an address gets when its creator names none.
///
/// # Errors
///
/// [`AddressesError::InvalidType`] when `ADDRESSES_DEFAULT_TYPE` isn't configured.
pub fn default_type() -> Result<String, AddressesError> {
    AddressesConfig::current().resolved_default_type()
}

/// A display label: the one configured for the type, else the `addresses::types.<key>`
/// translation (shipped for the six built-ins in every package language), else a headline of
/// the key (`head_office` → `Head Office`).
pub fn label(kind: &str) -> String {
    let key = key(kind);
    let config = AddressesConfig::current();
    if let Some(label) = config
        .types
        .entries()
        .into_iter()
        .find(|(configured, _)| *configured == key)
        .and_then(|(_, label)| label)
    {
        return label.to_owned();
    }
    let line = format!("{}::types.{key}", crate::NAMESPACE);
    let translated = translation::trans(&line);
    if translated != line && !translated.is_empty() {
        return translated;
    }
    headline(&key)
}

/// Laravel's `Str::headline` for a type key: words split at `_` and `-`, each letter after a
/// non-letter upper-cased (`2nd_floor` → `2Nd Floor`, as PHP's title case does).
pub(crate) fn headline(key: &str) -> String {
    let mut titled = String::with_capacity(key.len());
    let mut previous_letter = false;
    for character in key.chars() {
        if character.is_alphabetic() {
            if previous_letter {
                titled.extend(character.to_lowercase());
            } else {
                titled.extend(character.to_uppercase());
            }
            previous_letter = true;
        } else {
            titled.push(character);
            previous_letter = false;
        }
    }
    titled
        .split(['_', '-', ' '])
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headlines_match_laravel() {
        for (key, expected) in [
            ("a1b", "A1B"),
            ("level2x", "Level2X"),
            ("x-y_z", "X Y Z"),
            ("head__office", "Head Office"),
            ("_lead", "Lead"),
            ("2nd_floor", "2Nd Floor"),
            ("abc-", "Abc"),
            ("q", "Q"),
        ] {
            assert_eq!(headline(key), expected, "{key}");
        }
    }

    #[test]
    fn keys_are_checked_by_shape() {
        assert!(is_valid_key("head_office-2"));
        assert!(!is_valid_key(""));
        assert!(!is_valid_key("Head"));
        assert!(!is_valid_key("a b"));
        assert!(!is_valid_key(&"a".repeat(256)));
        assert_eq!(key(" Billing\t"), "billing");
        assert_eq!(AddressType::from_key(" OFFICE "), Some(AddressType::Office));
        assert_eq!(AddressType::from_key("postal"), None);
        assert_eq!(AddressType::Home.to_string(), "home");
        assert_eq!(AddressType::Work.as_ref(), "work");
    }
}
