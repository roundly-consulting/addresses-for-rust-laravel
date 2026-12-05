//! The `addresses` table, column for column the PHP twin's `create_addresses_table.php`.

use laravel::db::{AnyTransaction, Driver};

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("addresses", |table| {
            table.id();
            // `ADDRESSES_KEY_TYPE`: the crate's `uuid-keys` / `ulid-keys` feature picks the column.
            #[cfg(not(any(feature = "ulid-keys", feature = "uuid-keys")))]
            table.morphs("addressable");
            #[cfg(feature = "uuid-keys")]
            table.uuid_morphs("addressable");
            #[cfg(feature = "ulid-keys")]
            table.ulid_morphs("addressable");
            // Quoted, as the PHP twin writes it: the schema golden compares the DDL default.
            table.boolean("is_primary").default("0");
            table.string("type").default("default");
            table.string("name").nullable();
            table.string("city").nullable();
            table.string("street").nullable();
            table.string("postal_code").nullable();
            table.string("country_iso").nullable();
            table.jsonb("meta").nullable();
            table.timestamps();
            table.soft_deletes();
        })
        .await?;

    // At most one live primary per owner + type, enforced by the engine. Trashed rows hold no
    // slot: a deleted primary keeps its flag so a restore can undo the delete. Promotion locks
    // the owner's type group, which serialises it on MySQL/MariaDB; PostgreSQL's `FOR UPDATE`
    // can't see a row inserted after its snapshot, so this partial index refuses a second
    // racing primary and the promotion retries. SQLite gets the same index. MySQL and MariaDB
    // have no partial indexes.
    match tx.driver() {
        Driver::Postgres | Driver::Sqlite => {
            tx.query(
                "create unique index \"addresses_one_primary_per_type\" on \"addresses\" \
                 (\"addressable_type\", \"addressable_id\", \"type\") where \"is_primary\" and \"deleted_at\" is null",
            )
            .statement()
            .await?;
        }
        Driver::MySql | Driver::MariaDb => {}
    }

    Ok(())
}
