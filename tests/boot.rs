//! Boot checks: invalid settings stop the application.

mod common;

#[laravel::test]
async fn the_test_application_boots() {
    common::configure()
        .create()
        .boot()
        .await
        .unwrap_or_else(|error| panic!("{error}"));
}

#[laravel::test]
async fn an_invalid_setting_stops_the_boot() {
    for (key, value) in [("ADDRESSES_KEY_TYPE", "uuid"), ("ADDRESSES_DEFAULT_TYPE", "postal")] {
        let booted = common::configure().with_env(key, value).create().boot().await;
        assert!(booted.is_err(), "{key}={value} booted");
    }
}

#[test]
fn a_malformed_environment_value_stops_the_build() {
    for (key, value) in [
        ("ADDRESSES_TYPES", "default,Head Office"),
        ("ADDRESSES_NORMALISE_COUNTRY", "maybe"),
    ] {
        let built = std::panic::catch_unwind(|| common::configure().with_env(key, value).create());
        assert!(built.is_err(), "{key}={value} built");
    }
}

fn create_without_migration() -> laravel::foundation::Application {
    common::configure()
        .with_env("ADDRESSES_RUN_MIGRATIONS", "false")
        .create()
}

#[laravel::test(app = create_without_migration)]
async fn the_migration_can_be_left_to_the_host(app: laravel::foundation::Application) -> laravel::Result<()> {
    let _ = &app;
    let connection = laravel::db::default_connection()?;
    assert!(connection.schema().has_table("companies").await?);
    assert!(!connection.schema().has_table("addresses").await?);
    Ok(())
}
