<!-- roundly-hero:start -->
<p align="center">
  <a href="https://roundly-consulting.com/open-source/docs/addresses-for-rust-laravel?utm_source=github&utm_medium=readme&utm_campaign=open-source&utm_content=addresses-for-rust-laravel">
    <img src="https://raw.githubusercontent.com/roundly-consulting/addresses-for-rust-laravel/main/art/hero.png" alt="Addresses for Rust Laravel — Roundly open source" width="100%">
  </a>
</p>
<!-- roundly-hero:end -->

<!-- roundly-badges:start -->
<p align="center">
  <a href="https://crates.io/crates/addresses-for-rust-laravel"><img src="https://img.shields.io/crates/v/addresses-for-rust-laravel?style=flat-square&label=release" alt="Latest release"></a>
  <a href="https://docs.rs/addresses-for-rust-laravel"><img src="https://img.shields.io/docsrs/addresses-for-rust-laravel?style=flat-square&label=docs.rs" alt="docs.rs"></a>
  <a href="https://github.com/roundly-consulting/addresses-for-rust-laravel/actions/workflows/run-tests.yml"><img src="https://img.shields.io/github/actions/workflow/status/roundly-consulting/addresses-for-rust-laravel/run-tests.yml?branch=main&style=flat-square&label=tests" alt="Tests"></a>
  <a href="https://github.com/roundly-consulting/addresses-for-rust-laravel/actions/workflows/lint.yml"><img src="https://img.shields.io/github/actions/workflow/status/roundly-consulting/addresses-for-rust-laravel/lint.yml?branch=main&style=flat-square&label=lint" alt="Lint"></a>
  <a href="https://donate.stripe.com/dRmeVe8FX5PF1Qd9pXcEw00"><img src="https://img.shields.io/badge/donate-support%20our%20open%20source-F24E29?style=flat-square&logo=stripe&logoColor=white" alt="Donate"></a>
  <a href="https://www.patreon.com/cw/roundly"><img src="https://img.shields.io/badge/patreon-become%20a%20patron-F96854?style=flat-square&logo=patreon&logoColor=white" alt="Patreon"></a>
  <a href="https://roundly-consulting.com/support-us?utm_source=github&utm_medium=readme&utm_campaign=open-source&utm_content=addresses-for-rust-laravel#crypto"><img src="https://img.shields.io/badge/crypto-BTC%20%C2%B7%20ETH%20%C2%B7%20BNB%20%C2%B7%20SOL-F7931A?style=flat-square&logo=bitcoin&logoColor=white" alt="Crypto"></a>
</p>
<!-- roundly-badges:end -->

# Addresses for Rust Laravel

Typed address books for your models: billing, shipping and your own types, one primary address
per type guarded by the database, soft deletes and country names. The Rust twin of
[addresses-for-laravel](https://github.com/roundly-consulting/addresses-for-laravel), on the same
table and wire formats.

## Installation

Requires Rust 1.99 and Laravel Rust 0.4.

```bash
cargo add addresses-for-rust-laravel
```

The crate's `sqlite`, `postgres` and `mysql` features are for its standalone builds, tests and
docs.rs only: your app's own `laravel-rust` driver feature (`database-postgres`, `database-mysql`
or `database-sqlite`) completes the build. Owners keyed by UUID or ULID take the `uuid-keys` /
`ulid-keys` feature in your `Cargo.toml`.

## Usage

Register the provider and give the model an address book:

```rust
use addresses_for_rust_laravel::{AddressData, AddressType, AddressesServiceProvider, HasAddresses, addresses};

impl HasAddresses for Company {}

providers.add(AddressesServiceProvider);
```

Then add, read and manage its addresses:

```rust
let hq = company
    .add_address(
        AddressData::new("Bratislava", "Hlavná 1", "811 01", "sk")
            .name("HQ")
            .kind(AddressType::Billing)
            .primary(true),                         // demotes the previous billing primary
    )
    .await?;

company.new_address()
    .kind(AddressType::Shipping)
    .city("Košice").street("Mlynská 2").postal_code("040 01").country("SK")
    .save().await?;

company.primary_address_of(AddressType::Billing).await?;      // Some(hq)
hq.formatted(", ");                                            // "HQ, Hlavná 1, 811 01 Bratislava, SK"

company.address_book().delete(&hq).await?;          // trashed: AddressDeleted
addresses().await?.restore(&hq).await?;             // back, as the primary again
```

<!-- roundly-docs:start -->
## Documentation

The full documentation (configuration, every feature and its API, and testing) lives on our
website: **[roundly-consulting.com/open-source/docs/addresses-for-rust-laravel](https://roundly-consulting.com/open-source/docs/addresses-for-rust-laravel?utm_source=github&utm_medium=readme&utm_campaign=open-source&utm_content=addresses-for-rust-laravel)**

Release notes are in [CHANGELOG.md](CHANGELOG.md). To contribute, see the
[contributing guide](https://github.com/roundly-consulting/.github/blob/main/CONTRIBUTING.md).
<!-- roundly-docs:end -->

<!-- roundly-support:start -->
## Support our work

This crate is free and open source, built and maintained by
[Roundly Consulting](https://roundly-consulting.com/open-source?utm_source=github&utm_medium=readme&utm_campaign=open-source&utm_content=addresses-for-rust-laravel).
If it saves you time, please consider supporting our open-source work — a one-time donation, a
monthly pledge on Patreon or a crypto donation helps fund maintenance, new features and new
packages.

<a href="https://donate.stripe.com/dRmeVe8FX5PF1Qd9pXcEw00"><img src="https://img.shields.io/badge/Donate-Support%20Roundly%20open%20source-F24E29?style=for-the-badge&logo=stripe&logoColor=white" alt="Donate to Roundly open source"></a>
<a href="https://www.patreon.com/cw/roundly"><img src="https://img.shields.io/badge/Patreon-Become%20a%20patron-F96854?style=for-the-badge&logo=patreon&logoColor=white" alt="Become a patron on Patreon"></a>
<a href="https://roundly-consulting.com/support-us?utm_source=github&utm_medium=readme&utm_campaign=open-source&utm_content=addresses-for-rust-laravel#crypto"><img src="https://img.shields.io/badge/Crypto-BTC%20%C2%B7%20ETH%20%C2%B7%20BNB%20%C2%B7%20SOL-F7931A?style=for-the-badge&logo=bitcoin&logoColor=white" alt="Donate crypto: BTC, ETH, BNB or SOL"></a>
<!-- roundly-support:end -->

## License

The MIT License (MIT). See [LICENSE.md](LICENSE.md).
