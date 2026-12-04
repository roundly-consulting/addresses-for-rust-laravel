//! Configurable types, labels, the default type and the validation rule.

mod common;

use addresses_for_rust_laravel::rules::valid_address_type;
use addresses_for_rust_laravel::types::{self, AddressType};
use addresses_for_rust_laravel::{AddressData, AddressesConfig, AddressesError, HasAddresses, TypeList, addresses};
use common::{Company, sk};
use laravel::model::create;
use laravel::testing::prelude::*;
use package_toolkit_for_rust_laravel::locale;

#[laravel::test(app = common::create)]
async fn ships_the_six_built_in_types_labelled_in_every_language(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let api = addresses().await?;
    assert_eq!(
        api.types(),
        vec!["default", "billing", "shipping", "home", "work", "office"]
    );
    assert_eq!(api.type_label("billing"), "Billing");
    assert_eq!(AddressType::Shipping.label(), "Shipping");
    locale::set("sk");
    assert_eq!(api.type_label(" BILLING "), "Fakturačná");
    assert_eq!(AddressType::Office.label(), "Kancelárska");
    Ok(())
}

#[laravel::test(app = common::create_with_custom_types)]
async fn stores_reads_and_labels_custom_types(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let company = create!(Company { name: "Acme" }).await?;
    let api = addresses().await?;
    assert_eq!(
        api.types(),
        vec!["default", "billing", "registered", "postal", "head_office"]
    );
    let registered = company.add_address(sk("A").kind(" Registered ").primary(true)).await?;
    assert_eq!(registered.type_key(), "registered");
    assert_eq!(registered.address_type(), None);
    assert_eq!(registered.type_label(), "Registered office");
    assert_eq!(api.type_label("head_office"), "Head Office");
    assert_eq!(api.type_label("postal"), "Postal");
    assert_eq!(
        company.primary_address_of("registered").await?.map(|a| a.id),
        Some(registered.id)
    );
    // One primary per custom type group, too.
    let second = company.add_address(sk("B").kind("registered").primary(true)).await?;
    assert_eq!(company.addresses_of_type("registered").await?.len(), 2);
    assert_eq!(
        company.primary_address_of("registered").await?.map(|a| a.id),
        Some(second.id)
    );
    // A built-in type left out of the list is refused.
    let refused = company.add_address(sk("C").kind(AddressType::Home)).await.err();
    assert!(matches!(refused, Some(AddressesError::InvalidType(kind)) if kind == "home"));
    assert!(types::allows("postal") && !types::allows("home"));
    assert!(types::resolve("POSTAL").is_ok_and(|kind| kind == "postal"));
    assert!(types::resolve("home").is_err());
    Ok(())
}

fn create_with_custom_default() -> Application {
    common::configure()
        .with_env("ADDRESSES_TYPES", "registered,postal")
        .with_env("ADDRESSES_DEFAULT_TYPE", " Registered ")
        .create()
}

#[laravel::test(app = create_with_custom_default)]
async fn uses_a_configured_custom_default_type(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let company = create!(Company { name: "Acme" }).await?;
    let address = company.add_address(sk("A")).await?;
    assert_eq!(address.type_key(), "registered");
    assert_eq!(types::default_type()?, "registered");
    assert_eq!(sk("A").type_key()?, "registered");
    assert_eq!(sk("A").kind("postal").type_key()?, "postal");
    // The factory takes the default type when `default` is left out.
    let built = addresses_for_rust_laravel::Address::factory().create().await?;
    assert_eq!(built.type_key(), "registered");
    Ok(())
}

// The test macro runs async functions; these need the application's config only.
#[allow(clippy::unused_async)]
#[laravel::test(app = common::create)]
async fn validates_input_against_the_configured_types(app: Application) -> laravel::Result<()> {
    let _ = &app;
    assert!(valid_address_type("type", " Billing ").is_ok());
    assert_eq!(
        valid_address_type("type", "postal").err().as_deref(),
        Some("The type field must be one of the configured address types.")
    );
    locale::set("sk");
    assert_eq!(
        valid_address_type("typ", "postal").err().as_deref(),
        Some("Pole typ musí byť jeden z nakonfigurovaných typov adresy.")
    );
    Ok(())
}

// The test macro runs async functions; these need the application's config only.
#[allow(clippy::unused_async)]
#[laravel::test(app = common::create)]
async fn validates_data_up_front(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let data = AddressData::new(" A ", "B", "C", "svk")
        .name(" HQ ")
        .kind("WORK")
        .primary(true);
    let validated = data.validated()?;
    assert_eq!(validated.city, "A");
    assert_eq!(validated.country_iso, "SVK");
    assert_eq!(validated.name.as_deref(), Some("HQ"));
    assert_eq!(validated.kind.as_deref(), Some("work"));
    assert!(validated.is_primary);
    assert_eq!(
        AddressData::new("A", "B", "C", "SK").validated()?.kind.as_deref(),
        Some("default")
    );
    assert!(matches!(
        AddressData::new("A", "B", "C", "S").validated(),
        Err(AddressesError::InvalidCountry(_))
    ));
    Ok(())
}

#[test]
fn type_lists_parse_labels_and_repeats() {
    let list: TypeList = "default, Billing ,postal=Postal address,billing=Invoices, blank= ,,"
        .parse()
        .unwrap_or_default();
    assert_eq!(
        list.entries(),
        vec![
            ("default", None),
            ("billing", Some("Invoices")),
            ("postal", Some("Postal address")),
            ("blank", None),
        ]
    );
    assert_eq!(list.to_string(), "default,billing=Invoices,postal=Postal address,blank");
    assert_eq!(TypeList::new().entries().len(), 6);
    assert_eq!(TypeList::from("").entries(), TypeList::builtin().entries());
    assert!("Head Office".parse::<TypeList>().is_err());
    assert!("=Label".parse::<TypeList>().is_err());
    let built = TypeList::builtin().with("Registered", Some("Registered office"));
    assert_eq!(
        built.entries().last().copied(),
        Some(("registered", Some("Registered office")))
    );
    let caught = std::panic::catch_unwind(|| TypeList::from("bad key"));
    assert!(caught.is_err());
}

#[test]
fn config_validation_names_the_setting() {
    let valid = AddressesConfig {
        run_migrations: true,
        key_type: "bigint".to_owned(),
        types: TypeList::builtin(),
        default_type: " ".to_owned(),
        normalise_country: true,
    };
    assert!(valid.validate().is_ok());
    assert_eq!(valid.resolved_default_type().ok().as_deref(), Some("default"));

    let uuid = AddressesConfig {
        key_type: "uuid".to_owned(),
        ..valid.clone()
    };
    assert!(
        uuid.validate()
            .is_err_and(|error| error.to_string().contains("ADDRESSES_KEY_TYPE"))
    );
    let default_left_out = AddressesConfig {
        types: TypeList::new().with("postal", None::<String>),
        ..valid.clone()
    };
    assert!(matches!(default_left_out.validate(), Err(AddressesError::InvalidType(kind)) if kind == "default"));
    let unknown_default = AddressesConfig {
        default_type: "nowhere".to_owned(),
        ..valid.clone()
    };
    assert!(unknown_default.validate().is_err());
    let mut bad_key = valid;
    bad_key.types = TypeList::new()
        .with("ok", None::<String>)
        .with("not ok", None::<String>);
    assert!(
        bad_key
            .validate()
            .is_err_and(|error| error.to_string().contains("ADDRESSES_TYPES"))
    );
}
