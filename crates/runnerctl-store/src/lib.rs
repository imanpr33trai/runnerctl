//! SQLite storage for runnerctl.
//!
//! A versioned-migration SQLite database (rusqlite, bundled) holding the
//! fleet registry rows and an append-only event log. The store speaks plain
//! string rows; `runnerctl-domain` converts between these rows and domain
//! types.

use std::path::{Path, PathBuf};

use chrono::{SecondsFormat, Utc};
use rusqlite::{Connection, params};
use thiserror::Error;

/// Errors returned by the store.
#[derive(Debug, Error)]
pub enum StoreError {
    /// A SQLite operation failed.
    #[error("sqlite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    /// An I/O failure (creating directories, renaming the legacy file).
    #[error("i/o error: {0}")]
    Io(#[from] std::io::Error),
    /// The database failed its integrity check.
    #[error("database integrity check failed: {0}")]
    Integrity(String),
    /// The database was written by a newer runnerctl and cannot be opened.
    #[error(
        "database was written by a newer version of runnerctl (schema version {found} > known {known}); upgrade runnerctl to open it"
    )]
    NewerSchema {
        /// The newest schema version found in the database.
        found: i64,
        /// The newest schema version this binary knows.
        known: i64,
    },
    /// A standard system directory is not available.
    #[error("standard directory not available")]
    Dirs,
    /// The legacy fleet registry file exists but does not parse.
    #[error("legacy fleet registry parse error in {0}: {1}")]
    LegacyParse(PathBuf, toml::de::Error),
}

/// A runner row as stored in the `runners` table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunnerRow {
    /// Runner ULID as a string.
    pub id: String,
    /// Human-readable label.
    pub label: String,
    /// Lifecycle state as the `RunnerState` variant name.
    pub state: String,
    /// The runner profile (e.g. `linux`, `macos`).
    pub profile: String,
    /// Optional repository ULID as a string.
    pub repository_id: Option<String>,
    /// Optional workflow ULID as a string.
    pub workflow_id: Option<String>,
}

/// An event-log row as stored in the `events` table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventRow {
    /// Monotonic event id (append order).
    pub id: i64,
    /// RFC3339 UTC timestamp.
    pub timestamp: String,
    /// Event kind (e.g. `runner.created`).
    pub kind: String,
    /// Optional runner ULID the event belongs to.
    pub runner_id: Option<String>,
    /// Human-readable detail.
    pub detail: String,
}

/// A new event to append to the event log; the store stamps the timestamp.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewEvent {
    /// Event kind (e.g. `runner.created`).
    pub kind: String,
    /// Optional runner ULID the event belongs to.
    pub runner_id: Option<String>,
    /// Human-readable detail.
    pub detail: String,
}

/// Ordered, embedded schema migrations; entry `i` is version `i + 1`. Each
/// migration runs in its own transaction and its version is recorded in
/// `schema_migrations`.
const MIGRATIONS: &[&str] = &[
    // v1: fleet registry rows, append-only event log, key/value meta.
    "
    CREATE TABLE runners (
        id TEXT PRIMARY KEY,
        label TEXT NOT NULL,
        state TEXT NOT NULL,
        profile TEXT NOT NULL,
        repository_id TEXT,
        workflow_id TEXT
    );
    CREATE TABLE events (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        timestamp TEXT NOT NULL,
        kind TEXT NOT NULL,
        runner_id TEXT,
        detail TEXT NOT NULL DEFAULT ''
    );
    CREATE TABLE meta (
        key TEXT PRIMARY KEY,
        value TEXT NOT NULL
    );
    ",
];

const SCHEMA_MIGRATIONS_TABLE: &str = "CREATE TABLE IF NOT EXISTS schema_migrations (
    version INTEGER PRIMARY KEY,
    applied_at TEXT NOT NULL
)";

/// Meta key guarding the one-time legacy fleet registry import.
const LEGACY_IMPORT_FLAG: &str = "legacy_import_done";

/// A handle to the runnerctl SQLite database.
#[derive(Debug)]
pub struct Store {
    conn: Connection,
}

impl Store {
    /// Path of the store database: `~/.local/share/runnerctl/runnerctl.db`.
    pub fn default_path() -> Result<PathBuf, StoreError> {
        let dir = dirs::data_dir().ok_or(StoreError::Dirs)?;
        Ok(dir.join("runnerctl").join("runnerctl.db"))
    }

    /// Opens (creating or migrating as needed) the database at `path`.
    ///
    /// In order: creates the parent directory, opens the connection, enables
    /// foreign keys, verifies integrity, applies pending migrations, and runs
    /// the one-time legacy fleet registry import.
    pub fn open(path: &Path) -> Result<Store, StoreError> {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(path)?;
        conn.pragma_update(None, "foreign_keys", true)?;
        let integrity: String = conn.query_row("PRAGMA integrity_check", [], |row| row.get(0))?;
        if integrity != "ok" {
            return Err(StoreError::Integrity(integrity));
        }
        let store = Store { conn };
        store.migrate()?;
        store.import_legacy_fleet()?;
        Ok(store)
    }

    /// Returns all runner rows in insertion order.
    pub fn list_runners(&self) -> Result<Vec<RunnerRow>, StoreError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, label, state, profile, repository_id, workflow_id
             FROM runners ORDER BY rowid",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(RunnerRow {
                id: row.get(0)?,
                label: row.get(1)?,
                state: row.get(2)?,
                profile: row.get(3)?,
                repository_id: row.get(4)?,
                workflow_id: row.get(5)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<RunnerRow>, rusqlite::Error>>()?)
    }

    /// Replaces all runner rows in one transaction.
    pub fn replace_runners(&self, rows: &[RunnerRow]) -> Result<(), StoreError> {
        self.with_transaction(|conn| {
            conn.execute("DELETE FROM runners", [])?;
            let mut stmt = conn.prepare(
                "INSERT INTO runners (id, label, state, profile, repository_id, workflow_id)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            )?;
            for row in rows {
                stmt.execute(params![
                    row.id,
                    row.label,
                    row.state,
                    row.profile,
                    row.repository_id,
                    row.workflow_id
                ])?;
            }
            Ok(())
        })
    }

    /// Inserts a runner row and appends its event row in one transaction.
    pub fn create_runner(&self, row: &RunnerRow, event: NewEvent) -> Result<(), StoreError> {
        self.with_transaction(|conn| {
            conn.execute(
                "INSERT INTO runners (id, label, state, profile, repository_id, workflow_id)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    row.id,
                    row.label,
                    row.state,
                    row.profile,
                    row.repository_id,
                    row.workflow_id
                ],
            )?;
            insert_event(conn, event)?;
            Ok(())
        })
    }

    /// Deletes the runner row and appends its event row in one transaction,
    /// returning whether a row was removed. A no-op remove appends nothing.
    pub fn remove_runner(&self, id: &str, event: NewEvent) -> Result<bool, StoreError> {
        self.with_transaction(|conn| {
            let changed = conn.execute("DELETE FROM runners WHERE id = ?1", params![id])?;
            if changed > 0 {
                insert_event(conn, event)?;
            }
            Ok(changed > 0)
        })
    }

    /// Returns event rows ordered by id ascending (oldest first), filtered by
    /// runner ULID when given. The event log is append-only: the store never
    /// updates or deletes event rows.
    pub fn list_events(&self, runner_id: Option<&str>) -> Result<Vec<EventRow>, StoreError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, timestamp, kind, runner_id, detail
             FROM events
             WHERE ?1 IS NULL OR runner_id = ?1
             ORDER BY id",
        )?;
        let rows = stmt.query_map(params![runner_id], |row| {
            Ok(EventRow {
                id: row.get(0)?,
                timestamp: row.get(1)?,
                kind: row.get(2)?,
                runner_id: row.get(3)?,
                detail: row.get(4)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<EventRow>, rusqlite::Error>>()?)
    }

    /// Applies pending migrations, each in its own transaction.
    fn migrate(&self) -> Result<(), StoreError> {
        self.conn.execute_batch(SCHEMA_MIGRATIONS_TABLE)?;
        let known = MIGRATIONS.len() as i64;
        let newest: Option<i64> =
            self.conn
                .query_row("SELECT MAX(version) FROM schema_migrations", [], |row| {
                    row.get(0)
                })?;
        if let Some(found) = newest
            && found > known
        {
            return Err(StoreError::NewerSchema { found, known });
        }
        for (index, sql) in MIGRATIONS.iter().enumerate() {
            let version = index as i64 + 1;
            if newest.is_some_and(|newest| version <= newest) {
                continue;
            }
            let applied_at = now_rfc3339();
            self.with_transaction(|conn| {
                conn.execute_batch(sql)?;
                conn.execute(
                    "INSERT INTO schema_migrations (version, applied_at) VALUES (?1, ?2)",
                    params![version, applied_at],
                )?;
                Ok(())
            })?;
        }
        Ok(())
    }

    /// Runs `f` inside a transaction, rolling back on error.
    fn with_transaction<T>(
        &self,
        f: impl FnOnce(&Connection) -> Result<T, StoreError>,
    ) -> Result<T, StoreError> {
        self.conn.execute_batch("BEGIN")?;
        match f(&self.conn) {
            Ok(value) => {
                self.conn.execute_batch("COMMIT")?;
                Ok(value)
            }
            Err(err) => {
                // Best-effort rollback; the original error is the one to report.
                let _ = self.conn.execute_batch("ROLLBACK");
                Err(err)
            }
        }
    }

    /// Path of the legacy fleet registry file: `~/.config/runnerctl/fleet.toml`.
    fn legacy_fleet_path() -> Result<PathBuf, StoreError> {
        let dir = dirs::config_dir().ok_or(StoreError::Dirs)?;
        Ok(dir.join("runnerctl").join("fleet.toml"))
    }

    /// One-time import of the legacy fleet registry, guarded by the
    /// `legacy_import_done` meta flag (not by file/database existence) so a
    /// crash at any point is recovered by the next open:
    ///
    /// - flag absent, file parses: runners and flag are committed in one
    ///   transaction, then the file is renamed to `fleet.toml.imported`;
    /// - flag absent, file unparseable: `open` fails and the file is left
    ///   untouched;
    /// - flag absent, file missing: only the flag is set;
    /// - flag present, file still present (crash between commit and rename):
    ///   the rename is finished best-effort.
    fn import_legacy_fleet(&self) -> Result<(), StoreError> {
        let legacy_path = Self::legacy_fleet_path()?;
        let mut imported_name = legacy_path
            .file_name()
            .ok_or_else(|| StoreError::Dirs)?
            .to_os_string();
        imported_name.push(".imported");
        let imported_path = legacy_path.with_file_name(imported_name);

        if self.meta_get(LEGACY_IMPORT_FLAG)?.is_some() {
            if legacy_path.exists() {
                rename_legacy_best_effort(&legacy_path, &imported_path);
            }
            return Ok(());
        }

        match std::fs::read_to_string(&legacy_path) {
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                // No legacy file: just record that the import ran.
                self.meta_set(LEGACY_IMPORT_FLAG, "1")?;
            }
            Err(err) => return Err(err.into()),
            Ok(text) => {
                let fleet: LegacyFleet = toml::from_str(&text)
                    .map_err(|err| StoreError::LegacyParse(legacy_path.clone(), err))?;
                // Insert the runners and the flag in one transaction: a crash
                // before the commit leaves fleet.toml in place and the flag
                // unset, so the next open re-imports.
                self.with_transaction(|conn| {
                    for runner in &fleet.runners {
                        conn.execute(
                            "INSERT INTO runners (id, label, state, profile, repository_id, workflow_id)
                             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                            params![
                                runner.id,
                                runner.label,
                                runner.state,
                                runner.profile,
                                runner.repository_id,
                                runner.workflow_id
                            ],
                        )?;
                    }
                    conn.execute(
                        "INSERT OR REPLACE INTO meta (key, value) VALUES (?1, ?2)",
                        params![LEGACY_IMPORT_FLAG, "1"],
                    )?;
                    Ok(())
                })?;
                // Only after the commit returns: a crash before this line
                // leaves the data in SQLite and the stray file for the next
                // open to rename.
                rename_legacy_best_effort(&legacy_path, &imported_path);
            }
        }
        Ok(())
    }

    /// Reads a value from the `meta` table.
    fn meta_get(&self, key: &str) -> Result<Option<String>, StoreError> {
        match self.conn.query_row(
            "SELECT value FROM meta WHERE key = ?1",
            params![key],
            |row| row.get(0),
        ) {
            Ok(value) => Ok(Some(value)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(err) => Err(err.into()),
        }
    }

    /// Writes a value to the `meta` table.
    fn meta_set(&self, key: &str, value: &str) -> Result<(), StoreError> {
        self.conn.execute(
            "INSERT OR REPLACE INTO meta (key, value) VALUES (?1, ?2)",
            params![key, value],
        )?;
        Ok(())
    }
}

/// Appends one event row; the timestamp is stamped here as RFC3339 UTC.
fn insert_event(conn: &Connection, event: NewEvent) -> Result<(), StoreError> {
    conn.execute(
        "INSERT INTO events (timestamp, kind, runner_id, detail) VALUES (?1, ?2, ?3, ?4)",
        params![now_rfc3339(), event.kind, event.runner_id, event.detail],
    )?;
    Ok(())
}

/// Renames the legacy registry file after a successful import.
///
/// Best-effort: the import data is already committed and the flag set, so a
/// failed rename only leaves the stray file for the next open to retry. A
/// missing file is expected when there is nothing left to rename.
fn rename_legacy_best_effort(from: &Path, to: &Path) {
    // Ignored on purpose: the import data is already committed and the flag
    // set, so a failed rename only leaves the stray file for the next open to
    // retry. A missing file is expected when there is nothing to rename.
    let _ = std::fs::rename(from, to);
}

/// Current UTC time as RFC3339 text.
fn now_rfc3339() -> String {
    Utc::now().to_rfc3339_opts(SecondsFormat::Micros, true)
}

/// The legacy `fleet.toml` shape, parsed during the one-time import.
#[derive(Debug, serde::Deserialize)]
struct LegacyFleet {
    #[serde(default)]
    runners: Vec<LegacyRunner>,
}

/// A legacy runner row; ids and optional ids are ULID strings.
#[derive(Debug, serde::Deserialize)]
struct LegacyRunner {
    id: String,
    label: String,
    state: String,
    profile: String,
    #[serde(default)]
    repository_id: Option<String>,
    #[serde(default)]
    workflow_id: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Mutex, OnceLock};

    /// One crate-wide lock serializing every test that mutates the process
    /// environment (`HOME`, `XDG_CONFIG_HOME`, `XDG_DATA_HOME`).
    fn env_lock() -> &'static Mutex<()> {
        static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
        LOCK.get_or_init(|| Mutex::new(()))
    }

    fn set_env(dir: &Path) {
        // SAFETY: the shared env_lock mutex serializes all tests that touch these vars.
        unsafe { std::env::set_var("HOME", dir) };
        unsafe { std::env::set_var("XDG_CONFIG_HOME", dir.join("xdg")) };
        unsafe { std::env::set_var("XDG_DATA_HOME", dir.join("data")) };
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("runnerctl-store-test-{tag}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A legacy fleet.toml in the current `FleetRegistry` TOML shape.
    #[cfg(not(target_os = "windows"))]
    fn legacy_fleet_toml() -> &'static str {
        "\
[[runners]]
id = \"01ARZ3NDEKTSV4RRFFQ69G5FAV\"
label = \"legacy-one\"
state = \"requested\"
profile = \"linux\"

[[runners]]
id = \"01ARZ3NDEKTSV4RRFFQ69G5FAW\"
label = \"legacy-two\"
state = \"requested\"
profile = \"macos\"
repository_id = \"01ARZ3NDEKTSV4RRFFQ69G5FAX\"
"
    }

    /// Writes a legacy fleet.toml under the isolated config dir.
    // `dirs::config_dir()` honors `XDG_CONFIG_HOME` only on Linux; on macOS
    // it resolves under the fake HOME set by `set_env`.
    #[cfg(not(target_os = "windows"))]
    fn seed_legacy_fleet(text: &str) -> (PathBuf, PathBuf) {
        let config_dir = dirs::config_dir().unwrap().join("runnerctl");
        std::fs::create_dir_all(&config_dir).unwrap();
        let fleet = config_dir.join("fleet.toml");
        std::fs::write(&fleet, text).unwrap();
        let imported = config_dir.join("fleet.toml.imported");
        (fleet, imported)
    }

    fn runner_row(id: &str, label: &str) -> RunnerRow {
        RunnerRow {
            id: id.to_string(),
            label: label.to_string(),
            state: "Requested".to_string(),
            profile: "linux".to_string(),
            repository_id: None,
            workflow_id: None,
        }
    }

    fn event(kind: &str, runner_id: &str, detail: &str) -> NewEvent {
        NewEvent {
            kind: kind.to_string(),
            runner_id: Some(runner_id.to_string()),
            detail: detail.to_string(),
        }
    }

    fn table_names(store: &Store) -> Vec<String> {
        let mut stmt = store
            .conn
            .prepare("SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY name")
            .unwrap();
        let names = stmt.query_map([], |row| row.get::<_, String>(0)).unwrap();
        names.map(|name| name.unwrap()).collect()
    }

    fn migration_versions(store: &Store) -> Vec<i64> {
        let mut stmt = store
            .conn
            .prepare("SELECT version FROM schema_migrations ORDER BY version")
            .unwrap();
        let versions = stmt.query_map([], |row| row.get::<_, i64>(0)).unwrap();
        versions.map(|version| version.unwrap()).collect()
    }

    #[test]
    fn open_creates_schema_once() {
        let _guard = env_lock().lock().unwrap();
        let dir = temp_dir("schema");
        set_env(&dir);
        let path = dir.join("db").join("runnerctl.db");

        let store = Store::open(&path).unwrap();
        let tables = table_names(&store);
        for table in ["events", "meta", "runners", "schema_migrations"] {
            assert!(
                tables.iter().any(|name| name == table),
                "missing table {table}"
            );
        }
        assert_eq!(migration_versions(&store), vec![1]);
        let foreign_keys: i64 = store
            .conn
            .query_row("PRAGMA foreign_keys", [], |row| row.get(0))
            .unwrap();
        assert_eq!(foreign_keys, 1);
        drop(store);

        // Reopening is a no-op: no duplicate migration rows, no error.
        let reopened = Store::open(&path).unwrap();
        assert_eq!(migration_versions(&reopened), vec![1]);

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn open_rejects_database_from_newer_version() {
        let _guard = env_lock().lock().unwrap();
        let dir = temp_dir("newer-schema");
        set_env(&dir);
        let path = dir.join("runnerctl.db");
        drop(Store::open(&path).unwrap());

        let conn = Connection::open(&path).unwrap();
        conn.execute(
            "INSERT INTO schema_migrations (version, applied_at) VALUES (?1, ?2)",
            params![MIGRATIONS.len() as i64 + 1, now_rfc3339()],
        )
        .unwrap();
        drop(conn);

        let err = Store::open(&path).unwrap_err();
        assert!(err.to_string().contains("newer"), "unexpected error: {err}");

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn open_fails_on_non_database_file() {
        let _guard = env_lock().lock().unwrap();
        let dir = temp_dir("not-a-db");
        set_env(&dir);
        let path = dir.join("runnerctl.db");
        std::fs::write(&path, b"not a database").unwrap();

        assert!(Store::open(&path).is_err());

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn create_runner_appends_event_in_one_transaction() {
        let _guard = env_lock().lock().unwrap();
        let dir = temp_dir("create-event");
        set_env(&dir);
        let path = dir.join("runnerctl.db");
        let store = Store::open(&path).unwrap();

        let row = runner_row("01ARZ3NDEKTSV4RRFFQ69G5FAV", "runner-one");
        store
            .create_runner(&row, event("runner.created", &row.id, "runner-one"))
            .unwrap();

        let events = store.list_events(None).unwrap();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].kind, "runner.created");
        assert_eq!(events[0].runner_id.as_deref(), Some(row.id.as_str()));
        assert_eq!(events[0].detail, "runner-one");
        assert!(chrono::DateTime::parse_from_rfc3339(&events[0].timestamp).is_ok());

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn remove_runner_appends_event_only_when_removed() {
        let _guard = env_lock().lock().unwrap();
        let dir = temp_dir("remove-event");
        set_env(&dir);
        let path = dir.join("runnerctl.db");
        let store = Store::open(&path).unwrap();

        let row = runner_row("01ARZ3NDEKTSV4RRFFQ69G5FAV", "runner-one");
        store
            .create_runner(&row, event("runner.created", &row.id, "runner-one"))
            .unwrap();
        assert!(
            store
                .remove_runner(&row.id, event("runner.removed", &row.id, "runner-one"))
                .unwrap()
        );
        // A no-op remove appends no event.
        assert!(
            !store
                .remove_runner(&row.id, event("runner.removed", &row.id, "runner-one"))
                .unwrap()
        );

        let events = store.list_events(None).unwrap();
        // The create and the remove events; the no-op remove appended nothing.
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].kind, "runner.created");
        assert_eq!(events[1].kind, "runner.removed");
        assert_eq!(events[1].runner_id.as_deref(), Some(row.id.as_str()));
        assert_eq!(events[1].detail, "runner-one");

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn list_events_filters_by_runner_and_orders_by_id() {
        let _guard = env_lock().lock().unwrap();
        let dir = temp_dir("list-events");
        set_env(&dir);
        let path = dir.join("runnerctl.db");
        let store = Store::open(&path).unwrap();

        let one = runner_row("01ARZ3NDEKTSV4RRFFQ69G5FAV", "runner-one");
        let two = runner_row("01ARZ3NDEKTSV4RRFFQ69G5FAW", "runner-two");
        store
            .create_runner(&one, event("runner.created", &one.id, "runner-one"))
            .unwrap();
        store
            .create_runner(&two, event("runner.created", &two.id, "runner-two"))
            .unwrap();
        store
            .remove_runner(&one.id, event("runner.removed", &one.id, "runner-one"))
            .unwrap();

        let all = store.list_events(None).unwrap();
        let ids: Vec<i64> = all.iter().map(|event| event.id).collect();
        assert_eq!(ids, vec![1, 2, 3]);
        let for_one: Vec<&EventRow> = all
            .iter()
            .filter(|event| event.runner_id.as_deref() == Some(one.id.as_str()))
            .collect();
        assert_eq!(for_one.len(), 2);
        assert_eq!(store.list_events(Some(&two.id)).unwrap().len(), 1);

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn replace_runners_replaces_all_rows() {
        let _guard = env_lock().lock().unwrap();
        let dir = temp_dir("replace-runners");
        set_env(&dir);
        let path = dir.join("runnerctl.db");
        let store = Store::open(&path).unwrap();

        let one = runner_row("01ARZ3NDEKTSV4RRFFQ69G5FAV", "runner-one");
        store
            .create_runner(&one, event("runner.created", &one.id, "runner-one"))
            .unwrap();
        let two = runner_row("01ARZ3NDEKTSV4RRFFQ69G5FAW", "runner-two");
        let three = runner_row("01ARZ3NDEKTSV4RRFFQ69G5FAX", "runner-three");
        store
            .replace_runners(&[two.clone(), three.clone()])
            .unwrap();

        assert_eq!(store.list_runners().unwrap(), vec![two, three]);

        std::fs::remove_dir_all(&dir).ok();
    }

    // Windows: `dirs` resolves store paths from the real user profile and
    // ignores the environment, so tests that open the default database or
    // seed the config dir would race on `%APPDATA%\runnerctl`; they only run
    // where `HOME` isolation works.
    #[test]
    #[cfg(not(target_os = "windows"))]
    fn import_runs_once_and_renames_legacy_file() {
        let _guard = env_lock().lock().unwrap();
        let dir = temp_dir("import-happy");
        set_env(&dir);
        let (fleet, imported) = seed_legacy_fleet(legacy_fleet_toml());

        let store = Store::open(&Store::default_path().unwrap()).unwrap();
        let runners = store.list_runners().unwrap();
        assert_eq!(runners.len(), 2);
        assert_eq!(runners[0].id, "01ARZ3NDEKTSV4RRFFQ69G5FAV");
        assert_eq!(runners[0].label, "legacy-one");
        assert_eq!(runners[0].state, "requested");
        assert_eq!(runners[0].profile, "linux");
        assert_eq!(
            runners[1].repository_id.as_deref(),
            Some("01ARZ3NDEKTSV4RRFFQ69G5FAX")
        );
        drop(store);

        // The legacy file is renamed, never deleted.
        assert!(!fleet.exists());
        assert_eq!(
            std::fs::read_to_string(&imported).unwrap(),
            legacy_fleet_toml()
        );

        // A second open does not re-import.
        let reopened = Store::open(&Store::default_path().unwrap()).unwrap();
        assert_eq!(reopened.list_runners().unwrap().len(), 2);

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    #[cfg(not(target_os = "windows"))]
    fn import_sets_flag_without_legacy_file() {
        let _guard = env_lock().lock().unwrap();
        let dir = temp_dir("import-missing");
        set_env(&dir);

        let store = Store::open(&Store::default_path().unwrap()).unwrap();
        assert_eq!(
            store.meta_get(LEGACY_IMPORT_FLAG).unwrap().as_deref(),
            Some("1")
        );

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    #[cfg(not(target_os = "windows"))]
    fn import_renames_stray_legacy_file_when_flag_set() {
        let _guard = env_lock().lock().unwrap();
        let dir = temp_dir("import-flag-stray");
        set_env(&dir);
        // First open sets the flag (crash-after-commit simulation setup).
        drop(Store::open(&Store::default_path().unwrap()).unwrap());
        let (fleet, imported) = seed_legacy_fleet(legacy_fleet_toml());

        Store::open(&Store::default_path().unwrap()).unwrap();
        assert!(!fleet.exists());
        assert_eq!(
            std::fs::read_to_string(&imported).unwrap(),
            legacy_fleet_toml()
        );

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    #[cfg(not(target_os = "windows"))]
    fn import_commits_before_rename() {
        let _guard = env_lock().lock().unwrap();
        let dir = temp_dir("import-commit-order");
        set_env(&dir);
        let (fleet, imported) = seed_legacy_fleet(legacy_fleet_toml());
        // Make the post-commit rename fail: the target exists as a directory.
        std::fs::create_dir(&imported).unwrap();

        // The import transaction commits (runners queryable, flag set) even
        // though the rename failed, proving the rename happens only after the
        // commit returns.
        let store = Store::open(&Store::default_path().unwrap()).unwrap();
        assert_eq!(store.list_runners().unwrap().len(), 2);
        assert_eq!(
            store.meta_get(LEGACY_IMPORT_FLAG).unwrap().as_deref(),
            Some("1")
        );
        assert!(fleet.exists());
        assert!(imported.is_dir());

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    #[cfg(not(target_os = "windows"))]
    fn import_fails_on_unparseable_legacy_file() {
        let _guard = env_lock().lock().unwrap();
        let dir = temp_dir("import-broken");
        set_env(&dir);
        let (fleet, imported) = seed_legacy_fleet("this is not toml");

        let err = Store::open(&Store::default_path().unwrap()).unwrap_err();
        assert!(
            err.to_string().contains("fleet.toml"),
            "unexpected error: {err}"
        );
        // The file is left untouched and no .imported copy is created.
        assert!(fleet.exists());
        assert_eq!(std::fs::read_to_string(&fleet).unwrap(), "this is not toml");
        assert!(!imported.exists());

        std::fs::remove_dir_all(&dir).ok();
    }
}
