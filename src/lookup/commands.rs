use ::laravel::console::{Console, command};
use ::laravel::container::Inject;
use ::laravel::prelude::*;

use crate::lookup::service::PostcodeLookup;

/// Download postal codes from GeoNames into the database.
///
/// Only `{CC}.zip` is fetched from <https://download.geonames.org/export/zip/> (CC BY 4.0). For GB that is the file
/// of outward codes: the full Royal Mail file is never downloaded.
#[command("postcodes:install")]
pub async fn install_postcodes(
    /// Comma-separated ISO 3166-1 alpha-2 country codes, for example DE,FR,US.
    #[arg(long, required = true, value_delimiter = ',')]
    country: Vec<String>,
    /// Delete the country's rows first, so postal codes GeoNames has dropped disappear.
    #[arg(long)]
    replace: bool,
    console: &mut Console,
    lookup: Inject<PostcodeLookup>,
) -> ::laravel::Result<u8> {
    let mut failed = 0_u8;

    for country in &country {
        console.line(format!("Installing {}...", country.trim().to_ascii_uppercase()));

        match lookup.install(country, replace).await {
            Ok(report) => console.info(format!(
                "{}: {} row(s) written, {} skipped, {} in the table. File date: {}.",
                report.country,
                report.rows,
                report.skipped,
                report.total,
                report.source_date.as_deref().unwrap_or("unknown")
            )),
            Err(error) => {
                console.error(format!("{}: {error}", country.trim().to_ascii_uppercase()));
                failed = failed.saturating_add(1);
            }
        }
    }

    if failed > 0 {
        console.error(format!("{failed} country file(s) could not be installed."));

        return Ok(1);
    }

    console.line("Postal code data by GeoNames (https://www.geonames.org), licensed CC BY 4.0.");

    Ok(0)
}

/// Show which countries are installed, with the date of the GeoNames file.
#[command("postcodes:status")]
pub async fn postcodes_status(console: &mut Console, lookup: Inject<PostcodeLookup>) -> ::laravel::Result<u8> {
    let imports = lookup.status().await?;

    if imports.is_empty() {
        console.info("No postal codes installed yet. Run postcodes:install --country=DE,FR,US.");

        return Ok(0);
    }

    console.table(
        ["Country", "Rows", "File date", "Imported"],
        imports.iter().map(|import| {
            [
                import.country_code.clone(),
                import.row_count.to_string(),
                import.source_date.clone().unwrap_or_else(|| "-".to_owned()),
                import.imported_at.for_humans(),
            ]
        }),
    );

    Ok(0)
}
