//! Address books: adding, reading, the builder, the model helpers and the scopes.

mod common;

use addresses_for_rust_laravel::models::scopes;
use addresses_for_rust_laravel::{
    Address, AddressBook, AddressData, AddressResource, AddressType, AddressesError, HasAddresses, ModelRef, addresses,
    addresses_of,
};
use common::{Company, Person, sk};
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::json;

#[laravel::test(app = common::create)]
async fn adds_a_trimmed_normalised_address_of_the_default_type(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let company = create!(Company { name: "Acme" }).await?;
    let address = company
        .add_address(AddressData::new(" Bratislava ", " Hlavná 1 ", " 811 01 ", " sk ").name("  "))
        .await?;
    assert_eq!(address.city.as_deref(), Some("Bratislava"));
    assert_eq!(address.street.as_deref(), Some("Hlavná 1"));
    assert_eq!(address.postal_code.as_deref(), Some("811 01"));
    assert_eq!(address.country_iso.as_deref(), Some("SK"));
    assert_eq!(address.name, None);
    assert_eq!(address.type_key(), "default");
    assert_eq!(address.address_type(), Some(AddressType::Default));
    assert!(!address.is_primary);
    assert_eq!(address.addressable(), ModelRef::of(&company));
    assert!(address.is_owned_by(&company.address_owner()));
    assert!(company.has_addresses().await?);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn reads_the_book_oldest_first_by_type_and_primary(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let company = create!(Company { name: "Acme" }).await?;
    let other = create!(Person { name: "Ada" }).await?;
    assert!(!company.has_addresses().await?);
    let home = company.add_address(sk("A").kind(AddressType::Home)).await?;
    let billing = company
        .add_address(sk("B").kind(AddressType::Billing).primary(true))
        .await?;
    let second_billing = company.add_address(sk("C").kind("BILLING")).await?;
    other.add_address(sk("D").primary(true)).await?;

    let all: Vec<i64> = company.all_addresses().await?.iter().map(|a| a.id).collect();
    assert_eq!(all, vec![home.id, billing.id, second_billing.id]);
    let of_type: Vec<i64> = company
        .addresses_of_type(AddressType::Billing)
        .await?
        .iter()
        .map(|a| a.id)
        .collect();
    assert_eq!(of_type, vec![billing.id, second_billing.id]);
    assert_eq!(company.primary_address().await?.map(|a| a.id), Some(billing.id));
    assert_eq!(
        company.primary_address_of(" Billing ").await?.map(|a| a.id),
        Some(billing.id)
    );
    assert!(company.primary_address_of(AddressType::Home).await?.is_none());
    assert_eq!(
        company
            .address_of_type(AddressType::Billing, false)
            .await?
            .map(|a| a.id),
        Some(billing.id)
    );
    assert_eq!(
        company.address_of_type(AddressType::Billing, true).await?.map(|a| a.id),
        Some(billing.id)
    );
    assert!(company.address_of_type(AddressType::Home, true).await?.is_none());
    assert_eq!(
        company.address_of_type(AddressType::Home, false).await?.map(|a| a.id),
        Some(home.id)
    );

    let book = addresses_of(&company);
    assert_eq!(book.owner(), &company.address_owner());
    assert_eq!(book.all().await?.len(), 3);
    assert_eq!(AddressBook::new(other.address_owner()).all().await?.len(), 1);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn the_builder_adds_through_the_book_and_names_missing_fields(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let company = create!(Company { name: "Acme" }).await?;
    let saved = company
        .new_address()
        .kind(AddressType::Office)
        .name("HQ")
        .city("Bratislava")
        .street("Hlavná 1")
        .postal_code("811 01")
        .country("sk")
        .meta(json!({"floor": 3}))
        .primary(true)
        .save()
        .await?;
    assert_eq!(saved.type_key(), "office");
    assert!(saved.is_primary);
    assert_eq!(saved.meta, Some(json!({"floor": 3})));

    let error = company
        .new_address()
        .city("Bratislava")
        .street("  ")
        .save()
        .await
        .err()
        .unwrap_or_else(|| panic!("an incomplete address was saved"));
    assert!(
        matches!(&error, AddressesError::Incomplete(missing) if *missing == vec!["street", "postal_code", "country"])
    );
    assert_eq!(
        error.to_string(),
        "The address is missing required field(s): [street, postal_code, country]."
    );
    Ok(())
}

#[laravel::test(app = common::create)]
async fn refuses_bad_countries_types_and_owner_keys(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let company = create!(Company { name: "Acme" }).await?;
    let country = company
        .add_address(AddressData::new("A", "B", "C", "Slovakia"))
        .await
        .err();
    assert!(matches!(&country, Some(AddressesError::InvalidCountry(value)) if value == "Slovakia"));
    let kind = company.add_address(sk("A").kind("postal")).await.err();
    assert!(matches!(&kind, Some(AddressesError::InvalidType(value)) if value == "postal"));
    assert_eq!(
        kind.map_or_else(String::new, |error| error.to_string()),
        "The address type [postal] is not one of the configured address types (addresses.types)."
    );
    let key = addresses()
        .await?
        .add(&ModelRef::new("team", "0190abc"), sk("A"))
        .await
        .err();
    assert!(matches!(key, Some(AddressesError::UnsupportedKey(_))));
    assert_eq!(
        addresses().await?.all(&ModelRef::new("team", "7")).await?.len(),
        0,
        "a numeric string key is an integer key"
    );
    Ok(())
}

#[laravel::test(app = common::create_verbatim_countries)]
async fn verbatim_countries_are_trimmed_and_matched_case_insensitively(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let company = create!(Company { name: "Acme" }).await?;
    let address = company
        .add_address(AddressData::new("A", "B", "C", " Slovakia "))
        .await?;
    assert_eq!(address.country_iso.as_deref(), Some("Slovakia"));
    let found = Address::query().filter(scopes::in_country("slovakia")).get().await?;
    assert_eq!(found.len(), 1);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn scopes_filter_primary_type_and_country(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let company = create!(Company { name: "Acme" }).await?;
    company
        .add_address(sk("A").kind(AddressType::Billing).primary(true))
        .await?;
    company
        .add_address(AddressData::new("B", "B", "B", "SVK").kind(AddressType::Home))
        .await?;
    assert_eq!(Address::query().filter(scopes::primary()).count().await?, 1);
    assert_eq!(Address::query().filter(scopes::of_type(" HOME ")).count().await?, 1);
    assert_eq!(Address::query().filter(scopes::in_country(" sk ")).count().await?, 1);
    // Alpha-2 and alpha-3 aren't cross-mapped.
    assert_eq!(Address::query().filter(scopes::in_country("SV")).count().await?, 0);
    assert_eq!(Address::query().filter(scopes::in_country("svk")).count().await?, 1);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn the_model_query_stays_unscoped_while_package_reads_skip_trashed_rows(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let company = create!(Company { name: "Acme" }).await?;
    let address = company.add_address(sk("A")).await?;
    company.address_book().delete(&address).await?;
    assert_eq!(Address::query().count().await?, 1);
    assert_eq!(Address::not_trashed().count().await?, 0);
    assert_eq!(Address::only_trashed().count().await?, 1);
    assert!(common::stored(address.id).await.is_trashed());
    assert!(company.all_addresses().await?.is_empty());
    assert!(!company.has_addresses().await?);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn formats_the_populated_lines(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let company = create!(Company { name: "Acme" }).await?;
    let mut address = company.add_address(sk("Bratislava").name("HQ")).await?;
    assert_eq!(address.formatted(", "), "HQ, Street 1, 811 01 Bratislava, SK");
    address.postal_code = Some("  ".to_owned());
    address.name = None;
    assert_eq!(address.formatted(" | "), "Street 1 | Bratislava | SK");
    address.city = None;
    address.street = None;
    address.country_iso = None;
    assert_eq!(address.formatted(", "), "");
    Ok(())
}

#[laravel::test(app = common::create)]
async fn country_names_fall_back_without_a_resolver(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let company = create!(Company { name: "Acme" }).await?;
    let address = company.add_address(sk("A")).await?;
    assert_eq!(address.country_name().await, None);
    assert_eq!(addresses().await?.country_name(" sk ").await, "SK");
    let resource = AddressResource::new(&address).await;
    assert_eq!(resource.country_name, None);
    assert_eq!(resource.kind, "default");
    let rendered = serde_json::to_value(&resource)?;
    assert!(rendered.get("deleted_at").is_none());
    assert!(rendered.get("addressable_type").is_none());
    testing_for_rust_laravel::json::assert_no_class_names(&rendered);
    Ok(())
}

#[laravel::test(app = common::create_with_countries)]
async fn a_bound_resolver_names_countries_and_geocodes(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let company = create!(Company { name: "Acme" }).await?;
    let mut address = company.add_address(sk("A")).await?;
    assert_eq!(address.country_name().await.as_deref(), Some("Slovakia"));
    address.country_iso = None;
    assert_eq!(address.country_name().await, None);
    assert_eq!(addresses().await?.country_name("xx").await, "XX");
    let resolver = laravel::resolve::<dyn addresses_for_rust_laravel::CountryResolver>().await?;
    let point = resolver.coordinates(&sk("A")).await;
    assert_eq!(point.map(|point| point.latitude), Some(48.1486));
    assert!(
        resolver
            .coordinates(&AddressData::new("A", "B", "C", "CZ"))
            .await
            .is_none()
    );
    Ok(())
}

#[laravel::test(app = common::create)]
async fn the_factory_builds_plain_typed_and_primary_rows(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let company = create!(Company { name: "Acme" }).await?;
    let owner = company.address_owner();
    let plain = Address::factory().for_owner(&owner).create().await?;
    assert_eq!(plain.type_key(), "default");
    assert!(!plain.is_primary);
    assert!(plain.is_owned_by(&owner));
    assert!(plain.name.is_some() && plain.city.is_some() && plain.country_iso.is_some());
    let billing = Address::factory()
        .for_owner(&owner)
        .billing()
        .primary()
        .create()
        .await?;
    assert_eq!(billing.address_type(), Some(AddressType::Billing));
    assert!(billing.is_primary);
    let shipping = Address::factory().for_owner(&owner).shipping().create().await?;
    assert_eq!(shipping.type_key(), "shipping");
    let custom = Address::factory()
        .for_owner(&owner)
        .of_type(" Legacy ")
        .create()
        .await?;
    assert_eq!(custom.type_key(), "legacy");
    assert_eq!(custom.address_type(), None);
    assert_eq!(custom.type_label(), "Legacy");
    // Rows of a type that isn't configured stay readable.
    assert_eq!(company.addresses_of_type("legacy").await?.len(), 1);
    Ok(())
}
