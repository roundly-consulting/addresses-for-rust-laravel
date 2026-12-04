//! The service provider: config, translations, the API and the migration.

use std::sync::Arc;

use laravel::config::{Config, Env};
use laravel::container::{Container, Registrar};
use laravel::embed::Embedded;
use laravel::foundation::ServiceProvider;
use package_toolkit_for_rust_laravel::translation;

use crate::NAMESPACE;
use crate::config::AddressesConfig;
use crate::contract::AddressesApi;
use crate::manager::AddressManager;

static LANG: Embedded = laravel::embed!("resources/lang");

laravel::db::migrations!(fn migrations = "database/migrations");

/// Registers the package: its config, translations, API and migration.
///
/// ```ignore
/// providers.add(AddressesServiceProvider);
/// ```
#[derive(Debug, Clone, Copy, Default)]
pub struct AddressesServiceProvider;

impl ServiceProvider for AddressesServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        package_toolkit_for_rust_laravel::configure(config, env);
        config.discover(env!("CARGO_CRATE_NAME"), env);
    }

    fn register(&self, app: &mut Registrar) {
        translation::register(NAMESPACE, &LANG);
        app.instance_as(Arc::new(AddressManager) as Arc<dyn AddressesApi>);
        if app.config().section::<AddressesConfig>().run_migrations {
            app.migrations().add(migrations());
        }
    }

    // `ServiceProvider` declares `boot` async.
    #[allow(clippy::unused_async_trait_impl)]
    async fn boot(&self, app: &Container) -> laravel::Result<()> {
        app.config().section::<AddressesConfig>().validate()?;
        Ok(())
    }
}
