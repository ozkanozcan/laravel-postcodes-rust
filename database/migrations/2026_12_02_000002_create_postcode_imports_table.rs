use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("postcode_imports", |table| {
            table.id();
            // The country whose file was imported, one row per country.
            table.char("country_code").length(2).unique();
            // The date of the downloaded file (the Last-Modified header of GeoNames), YYYY-MM-DD.
            table.string("source_date").length(10).nullable();
            // Where the file came from.
            table.string("source_url");
            // How many rows the country has after the import.
            table.big_integer("row_count").default(0);
            // When the import finished.
            table.timestamp("imported_at");
        })
        .await
}
