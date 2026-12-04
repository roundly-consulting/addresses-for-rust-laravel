# Changelog

All notable changes to `addresses-for-rust-laravel` are documented in this file. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
[Semantic Versioning](https://semver.org/).

## Unreleased

### Added

- Address books for host models (`HasAddresses`, `AddressBook`, `addresses()`), on the PHP twin's
  `addresses` table.
- One primary address per owner and type, guarded by a partial unique index on PostgreSQL and
  SQLite, with promotion, demotion and race retries.
- Built-in and configurable address types (`ADDRESSES_TYPES`, `ADDRESSES_DEFAULT_TYPE`) with
  en/sk labels and a validation rule.
- Soft deletes with restore and force delete; a restored primary yields to a newer one.
- Owner-scoped update and delete (`update_for`, `delete_for`) that check the stored row.
- Country code normalisation, a host `CountryResolver` for names and coordinates, `AddressResource`.
- `AddressCreated`, `AddressUpdated`, `AddressDeleted` and `PrimaryAddressChanged` events, sent
  after the commit.
- `AddressesFake` and the `testing` assertions.
- `Address::with_trashed()`, and `types::is_valid_key` is public.

### Fixed

- Deadlocks inside a write are retried (three attempts, as in PHP): the package error no longer
  hides the database error from the transaction.
- Text fields longer than their 255-character columns fail `AddressesError::TooLong` (422) on
  every engine instead of a database error on PostgreSQL and MySQL.
- An owner key written another way (`"05"`) owns the same addresses as `5`.
- Reading the settings outside an application falls back to the defaults instead of panicking.
- The fake keeps an update when the address is promoted afterwards, and its `restore` returns
  `false` for a live address and gives a deleted primary its slot back.
