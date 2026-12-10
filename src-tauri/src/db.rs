use sqlx::sqlite::{SqlitePool, SqlitePoolOptions, SqliteRow};
use sqlx::Row;
use std::collections::HashMap;

pub struct TrackerRow {
    pub id: String,
    pub pack_id: String,
    pub name: String,
    pub created_at: String,
}

fn row_to_tracker(row: SqliteRow) -> Result<TrackerRow, sqlx::Error> {
    Ok(TrackerRow {
        id: row.try_get("id")?,
        pack_id: row.try_get("pack_id")?,
        name: row.try_get("name")?,
        created_at: row.try_get("created_at")?,
    })
}

pub async fn init_pool(db_path: &str) -> Result<SqlitePool, sqlx::Error> {
    let pool = SqlitePoolOptions::new()
        .connect(&format!("sqlite://{}?mode=rwc", db_path))
        .await?;
    sqlx::migrate!("./migrations").run(&pool).await?;
    Ok(pool)
}

pub async fn create_tracker(
    pool: &SqlitePool,
    pack_id: &str,
    name: &str,
    variant_ids: &[String],
) -> Result<String, sqlx::Error> {
    let id = uuid::Uuid::new_v4().to_string();
    sqlx::query("INSERT INTO trackers (id, pack_id, name) VALUES (?, ?, ?)")
        .bind(&id)
        .bind(pack_id)
        .bind(name)
        .execute(pool)
        .await?;

    for variant_id in variant_ids {
        sqlx::query("INSERT INTO tracker_variants (tracker_id, variant_id) VALUES (?, ?)")
            .bind(&id)
            .bind(variant_id)
            .execute(pool)
            .await?;
    }

    Ok(id)
}

pub async fn list_trackers(pool: &SqlitePool) -> Result<Vec<TrackerRow>, sqlx::Error> {
    let rows = sqlx::query("SELECT id, pack_id, name, created_at FROM trackers ORDER BY created_at DESC")
        .fetch_all(pool)
        .await?;
    rows.into_iter().map(row_to_tracker).collect()
}

pub async fn get_tracker(pool: &SqlitePool, tracker_id: &str) -> Result<Option<TrackerRow>, sqlx::Error> {
    let row = sqlx::query("SELECT id, pack_id, name, created_at FROM trackers WHERE id = ?")
        .bind(tracker_id)
        .fetch_optional(pool)
        .await?;
    row.map(row_to_tracker).transpose()
}

pub async fn get_tracker_variant_ids(pool: &SqlitePool, tracker_id: &str) -> Result<Vec<String>, sqlx::Error> {
    let rows = sqlx::query("SELECT variant_id FROM tracker_variants WHERE tracker_id = ? ORDER BY variant_id")
        .bind(tracker_id)
        .fetch_all(pool)
        .await?;
    rows.into_iter().map(|r| r.try_get("variant_id")).collect()
}

pub async fn get_progress_map(
    pool: &SqlitePool,
    tracker_id: &str,
) -> Result<HashMap<(String, String, String, String), i64>, sqlx::Error> {
    let rows = sqlx::query(
        "SELECT variant_id, stage_id, group_id, objective_id, value FROM objective_progress WHERE tracker_id = ?",
    )
    .bind(tracker_id)
    .fetch_all(pool)
    .await?;

    let mut map = HashMap::new();
    for row in rows {
        let key = (
            row.try_get::<String, _>("variant_id")?,
            row.try_get::<String, _>("stage_id")?,
            row.try_get::<String, _>("group_id")?,
            row.try_get::<String, _>("objective_id")?,
        );
        map.insert(key, row.try_get::<i64, _>("value")?);
    }
    Ok(map)
}

pub async fn set_progress(
    pool: &SqlitePool,
    tracker_id: &str,
    variant_id: &str,
    stage_id: &str,
    group_id: &str,
    objective_id: &str,
    value: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO objective_progress (tracker_id, variant_id, stage_id, group_id, objective_id, value)
         VALUES (?, ?, ?, ?, ?, ?)
         ON CONFLICT (tracker_id, variant_id, stage_id, group_id, objective_id)
         DO UPDATE SET value = excluded.value",
    )
    .bind(tracker_id)
    .bind(variant_id)
    .bind(stage_id)
    .bind(group_id)
    .bind(objective_id)
    .bind(value)
    .execute(pool)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn test_pool() -> SqlitePool {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        sqlx::migrate!("./migrations").run(&pool).await.unwrap();
        pool
    }

    #[tokio::test]
    async fn creates_and_lists_trackers() {
        let pool = test_pool().await;
        let id = create_tracker(&pool, "ffxiv-zodiac", "My Relics", &["PLD".into(), "WAR".into()])
            .await
            .unwrap();

        let trackers = list_trackers(&pool).await.unwrap();
        assert_eq!(trackers.len(), 1);
        assert_eq!(trackers[0].id, id);
        assert_eq!(trackers[0].pack_id, "ffxiv-zodiac");

        let variant_ids = get_tracker_variant_ids(&pool, &id).await.unwrap();
        assert_eq!(variant_ids, vec!["PLD".to_string(), "WAR".to_string()]);
    }

    #[tokio::test]
    async fn round_trips_progress_values() {
        let pool = test_pool().await;
        let id = create_tracker(&pool, "ffxiv-zodiac", "My Relics", &["PLD".into()])
            .await
            .unwrap();

        set_progress(&pool, &id, "PLD", "relic", "", "broken_weapon", 1)
            .await
            .unwrap();
        set_progress(&pool, &id, "PLD", "relic", "", "broken_weapon", 1)
            .await
            .unwrap(); // upsert, not a duplicate row

        let progress = get_progress_map(&pool, &id).await.unwrap();
        assert_eq!(
            progress.get(&("PLD".to_string(), "relic".to_string(), "".to_string(), "broken_weapon".to_string())),
            Some(&1)
        );
        assert_eq!(progress.len(), 1);
    }
}
