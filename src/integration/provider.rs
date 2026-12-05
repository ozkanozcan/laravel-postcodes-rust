use ::laravel::config::{Config, Env};
use ::laravel::container::{Container, Registrar};
use ::laravel::foundation::ServiceProvider;

use crate::integration::config::PostcodesConfig;
use crate::integration::formatter::PostcodeFormatter;

/// Registers the `postcodes` config section and the [`PostcodeFormatter`] singleton. With the `lookup` feature it
/// also registers the migrations, the `PostcodeLookup` service and the `postcodes:install` and `postcodes:status`
/// commands.
///
/// ```ignore
/// Application::configure().with_providers(|providers| {
///     providers.add(laravel_postcodes::PostcodesServiceProvider);
/// })
/// ```
///
/// With the `lookup` feature run `laravel migrate` to create the tables, then `laravel postcodes:install
/// --country=DE,FR,US`. Booting fails when `POSTCODES_DEFAULT_COUNTRY` is set to an unknown country.
#[derive(Debug, Clone, Copy, Default)]
pub struct PostcodesServiceProvider;

#[cfg(feature = "lookup")]
::laravel::db::migrations!(fn migrations = "database/migrations");

impl ServiceProvider for PostcodesServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        config.discover(env!("CARGO_CRATE_NAME"), env);
    }

    fn register(&self, app: &mut Registrar) {
        #[cfg(feature = "lookup")]
        app.migrations().add(migrations());

        app.singleton(async |app| {
            Ok(PostcodeFormatter::from_config(
                app.config().section::<PostcodesConfig>(),
            ))
        });

        #[cfg(feature = "lookup")]
        app.singleton(async |app| {
            Ok(crate::lookup::PostcodeLookup::new(
                app.config().section::<PostcodesConfig>().clone(),
            ))
        });

        app.discover(env!("CARGO_CRATE_NAME"));
    }

    async fn boot(&self, app: &Container) -> ::laravel::Result<()> {
        let config = app.config().section::<PostcodesConfig>();

        if let Some(iso) = config
            .default_country
            .as_deref()
            .map(str::trim)
            .filter(|iso| !iso.is_empty())
            && crate::country(iso).is_none()
        {
            return Err(::laravel::Error::msg(format!(
                "POSTCODES_DEFAULT_COUNTRY: unknown country [{iso}]"
            )));
        }

        Ok(())
    }
}
