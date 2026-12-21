use sqlx::Row;
use sqlx::sqlite::{SqlitePool, SqlitePoolOptions, SqliteRow};
use std::collections::{HashMap, HashSet};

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

    for (position, variant_id) in variant_ids.iter().enumerate() {
        sqlx::query(
            "INSERT INTO tracker_variants (tracker_id, variant_id, position) VALUES (?, ?, ?)",
        )
        .bind(&id)
        .bind(variant_id)
        .bind(position as i64)
        .execute(pool)
        .await?;
    }

    Ok(id)
}

pub async fn list_trackers(pool: &SqlitePool) -> Result<Vec<TrackerRow>, sqlx::Error> {
    let rows =
        sqlx::query("SELECT id, pack_id, name, created_at FROM trackers ORDER BY created_at DESC")
            .fetch_all(pool)
            .await?;
    rows.into_iter().map(row_to_tracker).collect()
}

pub async fn get_tracker(
    pool: &SqlitePool,
    tracker_id: &str,
) -> Result<Option<TrackerRow>, sqlx::Error> {
    let row = sqlx::query("SELECT id, pack_id, name, created_at FROM trackers WHERE id = ?")
        .bind(tracker_id)
        .fetch_optional(pool)
        .await?;
    row.map(row_to_tracker).transpose()
}

/// The tracker's variant ids, in the order the user arranged them.
pub async fn get_tracker_variant_ids(
    pool: &SqlitePool,
    tracker_id: &str,
) -> Result<Vec<String>, sqlx::Error> {
    let rows = sqlx::query("SELECT variant_id FROM tracker_variants WHERE tracker_id = ? ORDER BY position, variant_id")
        .bind(tracker_id)
        .fetch_all(pool)
        .await?;
    rows.into_iter().map(|r| r.try_get("variant_id")).collect()
}

#[derive(Debug)]
pub enum ReorderError {
    /// The new order is not exactly the tracker's current variants.
    Mismatch,
    Db(sqlx::Error),
}

impl std::fmt::Display for ReorderError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ReorderError::Mismatch => write!(
                f,
                "new order must list each of the tracker's variants exactly once"
            ),
            ReorderError::Db(e) => write!(f, "{e}"),
        }
    }
}

impl From<sqlx::Error> for ReorderError {
    fn from(e: sqlx::Error) -> Self {
        ReorderError::Db(e)
    }
}

/// Stores a new display order for a tracker's variants. `variant_ids` must
/// list every variant of the tracker exactly once; nothing is added or removed.
pub async fn set_variant_order(
    pool: &SqlitePool,
    tracker_id: &str,
    variant_ids: &[String],
) -> Result<(), ReorderError> {
    let mut current = get_tracker_variant_ids(pool, tracker_id).await?;
    let mut requested = variant_ids.to_vec();
    current.sort();
    requested.sort();
    if current != requested {
        return Err(ReorderError::Mismatch);
    }

    let mut tx = pool.begin().await?;
    for (position, variant_id) in variant_ids.iter().enumerate() {
        sqlx::query(
            "UPDATE tracker_variants SET position = ? WHERE tracker_id = ? AND variant_id = ?",
        )
        .bind(position as i64)
        .bind(tracker_id)
        .bind(variant_id)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(())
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

pub async fn get_stage_notes(
    pool: &SqlitePool,
    tracker_id: &str,
) -> Result<HashMap<String, String>, sqlx::Error> {
    let rows = sqlx::query("SELECT stage_id, text FROM stage_notes WHERE tracker_id = ?")
        .bind(tracker_id)
        .fetch_all(pool)
        .await?;
    rows.iter()
        .map(|row| Ok((row.try_get("stage_id")?, row.try_get("text")?)))
        .collect()
}

/// Saves a stage's note; blank text deletes it.
pub async fn set_stage_note(
    pool: &SqlitePool,
    tracker_id: &str,
    stage_id: &str,
    text: &str,
) -> Result<(), sqlx::Error> {
    if text.trim().is_empty() {
        sqlx::query("DELETE FROM stage_notes WHERE tracker_id = ? AND stage_id = ?")
            .bind(tracker_id)
            .bind(stage_id)
            .execute(pool)
            .await?;
    } else {
        sqlx::query(
            "INSERT INTO stage_notes (tracker_id, stage_id, text) VALUES (?, ?, ?)
             ON CONFLICT (tracker_id, stage_id) DO UPDATE SET text = excluded.text",
        )
        .bind(tracker_id)
        .bind(stage_id)
        .bind(text)
        .execute(pool)
        .await?;
    }
    Ok(())
}

/// The groups open in a tracker, as `(variant_id, stage_id, group_id)`.
pub async fn get_open_groups(
    pool: &SqlitePool,
    tracker_id: &str,
) -> Result<HashSet<(String, String, String)>, sqlx::Error> {
    let rows =
        sqlx::query("SELECT variant_id, stage_id, group_id FROM open_groups WHERE tracker_id = ?")
            .bind(tracker_id)
            .fetch_all(pool)
            .await?;
    rows.iter()
        .map(|row| {
            Ok((
                row.try_get("variant_id")?,
                row.try_get("stage_id")?,
                row.try_get("group_id")?,
            ))
        })
        .collect()
}

/// Remembers whether a group is open for one variant of a tracker.
pub async fn set_group_open(
    pool: &SqlitePool,
    tracker_id: &str,
    variant_id: &str,
    stage_id: &str,
    group_id: &str,
    open: bool,
) -> Result<(), sqlx::Error> {
    let sql = if open {
        "INSERT OR IGNORE INTO open_groups (tracker_id, variant_id, stage_id, group_id)
         VALUES (?, ?, ?, ?)"
    } else {
        "DELETE FROM open_groups
         WHERE tracker_id = ? AND variant_id = ? AND stage_id = ? AND group_id = ?"
    };
    sqlx::query(sql)
        .bind(tracker_id)
        .bind(variant_id)
        .bind(stage_id)
        .bind(group_id)
        .execute(pool)
        .await?;
    Ok(())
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

/// Writes several objectives of one stage in a single transaction.
/// Each write is `(group_id, objective_id, value)`, with `""` for ungrouped objectives.
pub async fn set_progress_many(
    pool: &SqlitePool,
    tracker_id: &str,
    variant_id: &str,
    stage_id: &str,
    writes: &[(String, String, i64)],
) -> Result<(), sqlx::Error> {
    let mut tx = pool.begin().await?;
    for (group_id, objective_id, value) in writes {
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
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await
}

/// Deletes one tracker with its variants and progress, all or nothing.
pub async fn delete_tracker(pool: &SqlitePool, tracker_id: &str) -> Result<(), sqlx::Error> {
    let mut tx = pool.begin().await?;
    delete_tracker_rows(&mut tx, tracker_id).await?;
    tx.commit().await
}

/// Deletes every tracker of a pack in one transaction; returns how many went.
pub async fn delete_trackers_for_pack(
    pool: &SqlitePool,
    pack_id: &str,
) -> Result<usize, sqlx::Error> {
    let mut tx = pool.begin().await?;
    let ids: Vec<String> = sqlx::query("SELECT id FROM trackers WHERE pack_id = ?")
        .bind(pack_id)
        .fetch_all(&mut *tx)
        .await?
        .into_iter()
        .map(|r| r.try_get("id"))
        .collect::<Result<_, _>>()?;
    for id in &ids {
        delete_tracker_rows(&mut tx, id).await?;
    }
    tx.commit().await?;
    Ok(ids.len())
}

async fn delete_tracker_rows(
    tx: &mut sqlx::SqliteConnection,
    tracker_id: &str,
) -> Result<(), sqlx::Error> {
    for table in [
        "objective_progress",
        "tracker_variants",
        "stage_notes",
        "open_groups",
    ] {
        sqlx::query(&format!("DELETE FROM {table} WHERE tracker_id = ?"))
            .bind(tracker_id)
            .execute(&mut *tx)
            .await?;
    }
    sqlx::query("DELETE FROM trackers WHERE id = ?")
        .bind(tracker_id)
        .execute(&mut *tx)
        .await?;
    Ok(())
}

pub async fn tracker_counts_by_pack(
    pool: &SqlitePool,
) -> Result<HashMap<String, usize>, sqlx::Error> {
    let rows = sqlx::query("SELECT pack_id, COUNT(*) AS n FROM trackers GROUP BY pack_id")
        .fetch_all(pool)
        .await?;
    rows.into_iter()
        .map(|r| Ok((r.try_get("pack_id")?, r.try_get::<i64, _>("n")? as usize)))
        .collect()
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
        let id = create_tracker(
            &pool,
            "test-variants",
            "My Relics",
            &["PLD".into(), "WAR".into()],
        )
        .await
        .unwrap();

        let trackers = list_trackers(&pool).await.unwrap();
        assert_eq!(trackers.len(), 1);
        assert_eq!(trackers[0].id, id);
        assert_eq!(trackers[0].pack_id, "test-variants");

        let variant_ids = get_tracker_variant_ids(&pool, &id).await.unwrap();
        assert_eq!(variant_ids, vec!["PLD".to_string(), "WAR".to_string()]);
    }

    #[tokio::test]
    async fn keeps_variants_in_creation_order() {
        let pool = test_pool().await;
        let id = create_tracker(
            &pool,
            "test-variants",
            "My Relics",
            &["WAR".into(), "PLD".into(), "MNK".into()],
        )
        .await
        .unwrap();

        let variant_ids = get_tracker_variant_ids(&pool, &id).await.unwrap();
        assert_eq!(
            variant_ids,
            vec!["WAR".to_string(), "PLD".to_string(), "MNK".to_string()]
        );
    }

    #[tokio::test]
    async fn stores_a_new_variant_order_per_tracker() {
        let pool = test_pool().await;
        let a = create_tracker(
            &pool,
            "test-variants",
            "A",
            &["PLD".into(), "WAR".into(), "MNK".into()],
        )
        .await
        .unwrap();
        let b = create_tracker(
            &pool,
            "test-variants",
            "B",
            &["PLD".into(), "WAR".into(), "MNK".into()],
        )
        .await
        .unwrap();

        set_variant_order(&pool, &a, &["MNK".into(), "PLD".into(), "WAR".into()])
            .await
            .unwrap();

        assert_eq!(
            get_tracker_variant_ids(&pool, &a).await.unwrap(),
            vec!["MNK".to_string(), "PLD".to_string(), "WAR".to_string()]
        );
        assert_eq!(
            get_tracker_variant_ids(&pool, &b).await.unwrap(),
            vec!["PLD".to_string(), "WAR".to_string(), "MNK".to_string()],
            "other trackers keep their own order"
        );
    }

    #[tokio::test]
    async fn rejects_an_order_that_adds_or_drops_variants() {
        let pool = test_pool().await;
        let id = create_tracker(&pool, "test-variants", "A", &["PLD".into(), "WAR".into()])
            .await
            .unwrap();

        for bad in [
            vec!["PLD".to_string()],
            vec!["PLD".into(), "WAR".into(), "MNK".into()],
            vec!["PLD".into(), "PLD".into()],
        ] {
            assert!(matches!(
                set_variant_order(&pool, &id, &bad).await,
                Err(ReorderError::Mismatch)
            ));
        }
        assert_eq!(
            get_tracker_variant_ids(&pool, &id).await.unwrap(),
            vec!["PLD".to_string(), "WAR".to_string()]
        );
    }

    #[tokio::test]
    async fn migration_keeps_existing_trackers_in_alphabetical_order() {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        sqlx::raw_sql(include_str!("../migrations/0001_init.sql"))
            .execute(&pool)
            .await
            .unwrap();
        sqlx::raw_sql(
            "INSERT INTO trackers (id, pack_id, name) VALUES ('t1', 'test-variants', 'Old');
             INSERT INTO tracker_variants (tracker_id, variant_id) VALUES ('t1', 'WAR'), ('t1', 'MNK'), ('t1', 'PLD');",
        )
        .execute(&pool)
        .await
        .unwrap();
        sqlx::raw_sql(include_str!("../migrations/0002_variant_position.sql"))
            .execute(&pool)
            .await
            .unwrap();

        assert_eq!(
            get_tracker_variant_ids(&pool, "t1").await.unwrap(),
            vec!["MNK".to_string(), "PLD".to_string(), "WAR".to_string()]
        );
    }

    #[tokio::test]
    async fn set_progress_many_writes_all() {
        let pool = test_pool().await;
        let id = create_tracker(&pool, "p", "T", &["PLD".into()])
            .await
            .unwrap();
        let writes = vec![
            ("g".to_string(), "x".to_string(), 3),
            ("".to_string(), "a".to_string(), 1),
        ];
        set_progress_many(&pool, &id, "PLD", "s", &writes)
            .await
            .unwrap();

        let progress = get_progress_map(&pool, &id).await.unwrap();
        let key = |g: &str, o: &str| {
            (
                "PLD".to_string(),
                "s".to_string(),
                g.to_string(),
                o.to_string(),
            )
        };
        assert_eq!(progress.get(&key("g", "x")), Some(&3));
        assert_eq!(progress.get(&key("", "a")), Some(&1));
        assert_eq!(progress.len(), 2);

        set_progress_many(
            &pool,
            &id,
            "PLD",
            "s",
            &[("".to_string(), "a".to_string(), 0)],
        )
        .await
        .unwrap();
        let progress = get_progress_map(&pool, &id).await.unwrap();
        assert_eq!(progress.get(&key("", "a")), Some(&0));
        assert_eq!(progress.len(), 2);
    }

    #[tokio::test]
    async fn round_trips_progress_values() {
        let pool = test_pool().await;
        let id = create_tracker(&pool, "test-variants", "My Relics", &["PLD".into()])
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
            progress.get(&(
                "PLD".to_string(),
                "relic".to_string(),
                "".to_string(),
                "broken_weapon".to_string()
            )),
            Some(&1)
        );
        assert_eq!(progress.len(), 1);
    }

    async fn seed(pool: &SqlitePool, pack: &str, name: &str) -> String {
        let id = create_tracker(pool, pack, name, &["PLD".into(), "WAR".into()])
            .await
            .unwrap();
        set_progress(pool, &id, "PLD", "s", "", "o", 1)
            .await
            .unwrap();
        id
    }

    async fn rows_in(pool: &SqlitePool, table: &str) -> i64 {
        sqlx::query(&format!("SELECT COUNT(*) AS n FROM {table}"))
            .fetch_one(pool)
            .await
            .unwrap()
            .get("n")
    }

    #[tokio::test]
    async fn stage_notes_round_trip() {
        let pool = test_pool().await;
        let t = seed(&pool, "p", "A").await;
        set_stage_note(&pool, &t, "s1", "chest 2").await.unwrap();
        set_stage_note(&pool, &t, "s2", "other").await.unwrap();
        set_stage_note(&pool, &t, "s1", "chest 3\nby the door")
            .await
            .unwrap();
        let notes = get_stage_notes(&pool, &t).await.unwrap();
        assert_eq!(notes.len(), 2);
        assert_eq!(notes["s1"], "chest 3\nby the door");
        assert_eq!(notes["s2"], "other");
    }

    #[tokio::test]
    async fn blank_note_deletes_row() {
        let pool = test_pool().await;
        let t = seed(&pool, "p", "A").await;
        set_stage_note(&pool, &t, "s1", "chest 2").await.unwrap();
        set_stage_note(&pool, &t, "s1", "  ").await.unwrap();
        assert_eq!(rows_in(&pool, "stage_notes").await, 0);
        assert!(get_stage_notes(&pool, &t).await.unwrap().is_empty());
    }

    fn key(v: &str, s: &str, g: &str) -> (String, String, String) {
        (v.into(), s.into(), g.into())
    }

    #[tokio::test]
    async fn open_groups_round_trip() {
        let pool = test_pool().await;
        let t = seed(&pool, "p", "A").await;
        assert!(get_open_groups(&pool, &t).await.unwrap().is_empty());

        set_group_open(&pool, &t, "PLD", "animus", "skyfall_i", true)
            .await
            .unwrap();
        set_group_open(&pool, &t, "PLD", "animus", "skyfall_i", true)
            .await
            .unwrap();
        set_group_open(&pool, &t, "WAR", "animus", "skyfall_ii", true)
            .await
            .unwrap();
        let open = get_open_groups(&pool, &t).await.unwrap();
        assert_eq!(open.len(), 2);
        assert!(open.contains(&key("PLD", "animus", "skyfall_i")));
        assert!(open.contains(&key("WAR", "animus", "skyfall_ii")));

        set_group_open(&pool, &t, "PLD", "animus", "skyfall_i", false)
            .await
            .unwrap();
        let open = get_open_groups(&pool, &t).await.unwrap();
        assert!(!open.contains(&key("PLD", "animus", "skyfall_i")));
        assert_eq!(open.len(), 1);
    }

    #[tokio::test]
    async fn open_groups_work_for_a_kanban_tracker() {
        let pool = test_pool().await;
        let t = create_tracker(&pool, "kb", "Board", &["_".to_string()])
            .await
            .unwrap();
        set_group_open(&pool, &t, "_", "s1", "g", true)
            .await
            .unwrap();
        let open = get_open_groups(&pool, &t).await.unwrap();
        assert!(open.contains(&key("_", "s1", "g")));
    }

    #[tokio::test]
    async fn delete_tracker_removes_all_its_rows() {
        let pool = test_pool().await;
        let a = seed(&pool, "p", "A").await;
        let b = seed(&pool, "p", "B").await;
        set_stage_note(&pool, &a, "s", "note a").await.unwrap();
        set_stage_note(&pool, &b, "s", "note b").await.unwrap();
        set_group_open(&pool, &a, "PLD", "s", "g", true)
            .await
            .unwrap();
        set_group_open(&pool, &b, "PLD", "s", "g", true)
            .await
            .unwrap();

        delete_tracker(&pool, &a).await.unwrap();
        assert_eq!(rows_in(&pool, "stage_notes").await, 1);
        assert_eq!(rows_in(&pool, "open_groups").await, 1);

        assert!(get_tracker(&pool, &a).await.unwrap().is_none());
        assert!(get_tracker_variant_ids(&pool, &a).await.unwrap().is_empty());
        assert!(get_progress_map(&pool, &a).await.unwrap().is_empty());
        assert!(get_tracker(&pool, &b).await.unwrap().is_some());
        assert_eq!(get_tracker_variant_ids(&pool, &b).await.unwrap().len(), 2);
        assert_eq!(get_progress_map(&pool, &b).await.unwrap().len(), 1);
    }

    #[tokio::test]
    async fn delete_trackers_for_pack_only_touches_that_pack() {
        let pool = test_pool().await;
        seed(&pool, "p", "A").await;
        seed(&pool, "p", "B").await;
        let other = seed(&pool, "q", "C").await;

        assert_eq!(delete_trackers_for_pack(&pool, "p").await.unwrap(), 2);

        let left = list_trackers(&pool).await.unwrap();
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].id, other);
        assert_eq!(rows_in(&pool, "tracker_variants").await, 2);
        assert_eq!(rows_in(&pool, "objective_progress").await, 1);
        assert_eq!(delete_trackers_for_pack(&pool, "p").await.unwrap(), 0);
    }

    #[tokio::test]
    async fn tracker_counts_by_pack_groups() {
        let pool = test_pool().await;
        seed(&pool, "p", "A").await;
        seed(&pool, "p", "B").await;
        seed(&pool, "q", "C").await;

        let counts = tracker_counts_by_pack(&pool).await.unwrap();
        assert_eq!(counts.len(), 2);
        assert_eq!(counts["p"], 2);
        assert_eq!(counts["q"], 1);
    }
}
