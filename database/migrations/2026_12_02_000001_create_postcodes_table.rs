use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("postcodes", |table| {
            table.id();
            // ISO 3166-1 alpha-2 country code, upper case.
            table.char("country_code").length(2);
            // The postal code as GeoNames writes it (outward code only for GB, CA, NL, IE and a few more).
            table.string("postal_code").length(20);
            table.string("place_name").length(180);
            // First, second and third order subdivisions (state, county, community).
            table.string("admin1_name").length(100).nullable();
            table.string("admin1_code").length(20).nullable();
            table.string("admin2_name").length(100).nullable();
            table.string("admin2_code").length(20).nullable();
            table.string("admin3_name").length(100).nullable();
            table.string("admin3_code").length(20).nullable();
            // Estimated WGS 84 coordinates.
            table.double("latitude");
            table.double("longitude");
            // 1 estimated, 4 geonameid, 6 centroid of addresses or shape.
            table.small_integer("accuracy").nullable();
            // One row per place of a postal code; the import upserts on these three columns.
            table.unique(["country_code", "postal_code", "place_name"]);
            table.index(["country_code", "place_name"]);
            table.index(["latitude", "longitude"]);
        })
        .await
}
