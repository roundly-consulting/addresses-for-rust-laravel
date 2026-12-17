# Changelog

All notable changes to `addresses-for-rust-laravel` are documented in this file. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
[Semantic Versioning](https://semver.org/).

## 0.2.0 - 2026-12-17

### Changed

- Builds on Laravel Rust 0.4 (`laravel-rust = "0.4"`).
- **Breaking:** with `ulid-keys`, `OwnerId` is Laravel Rust's `laravel::str::Ulid` instead of the
  toolkit's removed `LowerUlid`. Owner keys still bind and store lower case, as PHP's `HasUlids`
  writes them, and read all upper or all lower case; a mixed-case spelling still names no owner.

## 0.1.0 - 2026-12-16

### Changed

- Builds on Laravel Rust 0.3 (`laravel-rust = "0.3"`); migrations take 0.3's `Transaction`.
- With `ulid-keys`, owner keys are the toolkit's `LowerUlid`: `addressable_id` is bound and stored
  lower case, as PHP's `HasUlids` writes it, so rows the PHP twin wrote match on PostgreSQL and SQLite.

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
- UUID and ULID owner keys (`ADDRESSES_KEY_TYPE=uuid|ulid`) with the `uuid-keys` / `ulid-keys`
  feature; `OwnerId` and `key_type()` name the build's key type.
- `RefKey` and `async_trait` are re-exported, so hosts need no toolkit line.

### Fixed

- `addresses()` and the country resolver return an error outside a running application instead of
  panicking.
- Integer owner keys must be canonical: `"05"`, `"+5"` and `" 5"` are refused, so one row never
  answers to several spellings.

- Deadlocks inside a write are retried (three attempts, as in PHP): the package error no longer
  hides the database error from the transaction.
- Text fields longer than their 255-character columns fail `AddressesError::TooLong` (422) on
  every engine instead of a database error on PostgreSQL and MySQL.
- An owner key written another way (`"05"`) owns the same addresses as `5`.
- Reading the settings outside an application falls back to the defaults instead of panicking.
- The fake keeps an update when the address is promoted afterwards, and its `restore` returns
  `false` for a live address and gives a deleted primary its slot back.
- The fake forgets a force-deleted address (no restore, no second delete) and shows a trashed
  address it restored, as the real actions do.
- `restore` re-reads the address under a lock, so a concurrent restore or delete can't revive it twice
  or write a stale primary flag.
- `scopes::in_country` qualifies its column, so it works in a join with another `country_iso`.
- The factory's `for_owner` panics on an owner key this build can't store instead of writing a
  placeholder owner.
