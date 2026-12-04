//! The PHP twin's contract fixtures: schema and wire shapes, byte for byte.

mod common;

use addresses_for_rust_laravel::{AddressData, AddressResource, AddressType, HasAddresses, addresses};
use common::Company;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

#[laravel::test(app = common::create)]
async fn the_schema_matches_the_php_twin(app: Application) -> laravel::Result<()> {
    let _ = &app;
    // The golden is the PHP twin's SQLite schema; the PostgreSQL leg checks behaviour only.
    if laravel::db::default_connection()?.driver() != laravel::db::Driver::Sqlite {
        return Ok(());
    }
    testing_for_rust_laravel::schema::assert_matches_golden(common::DIR, "contract/schema.sqlite.json", &["addresses"])
        .await
}

fn create_contract() -> Application {
    common::configure()
        .with_env(
            "ADDRESSES_TYPES",
            "default,billing,head_office,level-2,postal=Postal address",
        )
        .with_services(|app| {
            app.instance_as(std::sync::Arc::new(common::StaticCountries)
                as std::sync::Arc<dyn addresses_for_rust_laravel::CountryResolver>);
        })
        .create()
}

/// Ids relative to the first address (other legs keep counting).
fn normalise(value: &mut Value, first: i64) {
    if let Some(addresses) = value.get_mut("addresses").and_then(Value::as_array_mut) {
        for address in addresses {
            if let Some(id) = address.get("id").and_then(Value::as_i64) {
                address["id"] = json!(id - first + 1);
            }
        }
    }
}

#[laravel::test(app = create_contract)]
async fn the_wire_shapes_match_the_php_twin(app: Application) -> laravel::Result<()> {
    app.travel_to("2026-10-02T08:00:00Z".parse::<laravel::time::Timestamp>()?);
    let company = create!(Company { name: "Acme" }).await?;
    let billing = company
        .add_address(
            AddressData::new("Bratislava", "Hlavná 1", "811 01", " sk ")
                .name("HQ")
                .kind(AddressType::Billing)
                .primary(true)
                .meta(json!({"door": "B", "floor": 3})),
        )
        .await?;
    let plain = company
        .add_address(AddressData::new("Košice", "Mlynská 2", "040 01", "svk"))
        .await?;
    let api = addresses().await?;
    let types = api.types();
    let labels: serde_json::Map<String, Value> = types
        .iter()
        .map(|kind| (kind.clone(), Value::String(api.type_label(kind))))
        .collect();

    let mut actual = json!({
        "addresses": AddressResource::collection(&[billing.clone(), plain]).await,
        "formatted_with_separator": billing.formatted(" | "),
        "country_names": {
            "SK": api.country_name(" sk ").await,
            "XX": api.country_name("xx").await,
        },
        "types": types,
        "labels": labels,
    });
    normalise(&mut actual, billing.id);
    testing_for_rust_laravel::json::assert_no_class_names(&actual);
    testing_for_rust_laravel::goldens::assert_json_matches(common::DIR, "contract/wire.json", &actual);
    Ok(())
}
