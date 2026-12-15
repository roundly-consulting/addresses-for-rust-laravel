use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("companies", |table| {
            table.id();
            table.string("name").default("company");
        })
        .await?;
    tx.schema()
        .create("people", |table| {
            table.id();
            table.string("name").default("person");
        })
        .await?;
    // A host table that also has a `country_iso` column, for joins.
    tx.schema()
        .create("regions", |table| {
            table.id();
            table.string("country_iso");
        })
        .await
}
