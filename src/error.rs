//! The package's errors (the PHP `AddressesException` family).

/// Everything the package can fail with.
#[derive(Debug, Clone, thiserror::Error, laravel::errors::Status)]
pub enum AddressesError {
    /// The address belongs to another owner (`AddressOwnershipException`).
    #[error("The given address does not belong to this model.")]
    #[status(403)]
    Ownership,

    /// A pending address lacks required fields (`IncompleteAddressException`).
    #[error("The address is missing required field(s): [{}].", .0.join(", "))]
    #[status(422)]
    Incomplete(Vec<&'static str>),

    /// The type isn't one of the configured types (`InvalidAddressTypeException`).
    #[error("The address type [{0}] is not one of the configured address types (addresses.types).")]
    #[status(422)]
    InvalidType(String),

    /// The country isn't two or three letters (`InvalidCountryException`).
    #[error("The value [{0}] is not a country code: expected two or three letters (ISO 3166-1 alpha-2 or alpha-3).")]
    #[status(422)]
    InvalidCountry(String),

    /// A text field is longer than its column (`varchar(255)`) holds.
    #[error("The address field [{field}] may not be longer than {max} characters.")]
    #[status(422)]
    TooLong {
        /// The field (`name`, `city`, `street`, `postal_code`, `country_iso`).
        field: &'static str,
        /// The most characters it holds.
        max: usize,
    },

    /// A deleted address can't become primary (`TrashedAddressException`).
    #[error("A deleted address cannot be made primary; restore it first.")]
    #[status(409)]
    Trashed,

    /// The address has no stored row.
    #[error("No query results for model `Address` with the key `{0}`.")]
    #[status(404)]
    NotFound(i64),

    /// The owner's key isn't an integer (only `bigint` owner keys are supported).
    #[error("The owner [{0}] has a key the addresses table cannot store: only integer keys are supported.")]
    UnsupportedKey(String),

    /// The configuration is invalid.
    #[error("{0}")]
    InvalidConfiguration(String),

    /// A database or framework failure.
    #[error("{0}")]
    Framework(laravel::Error),
}

impl From<laravel::Error> for AddressesError {
    fn from(error: laravel::Error) -> Self {
        Self::lift(error)
    }
}

impl AddressesError {
    /// The error as it is, when a framework error wraps one.
    #[must_use]
    pub fn lift(error: laravel::Error) -> Self {
        error.downcast_ref::<Self>().cloned().unwrap_or(Self::Framework(error))
    }

    /// The error as a framework error, unwrapping a framework error the package wrapped, so a
    /// transaction still sees a deadlock (and retries) or a unique violation underneath.
    pub(crate) fn into_framework(self) -> laravel::Error {
        match self {
            Self::Framework(inner) => inner,
            other => laravel::Error::from(other),
        }
    }

    /// Whether a unique index refused the write (a racing primary).
    pub(crate) fn is_unique_violation(&self) -> bool {
        matches!(self, Self::Framework(error) if laravel::db::is_unique_violation(error))
    }
}

/// The package's result.
pub type Result<T, E = AddressesError> = std::result::Result<T, E>;
