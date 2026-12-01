use anyhow::{Context, Result};
use rusqlite::{Connection, OpenFlags};
use std::path::{Path, PathBuf};
use std::time::Duration;

const SCHEMA_VERSION: i64 = 1;

pub struct Storage {
    connection: Connection,
    path: PathBuf,
}

impl Storage {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref().to_path_buf();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).with_context(|| {
                format!("could not create database directory {}", parent.display())
            })?;
        }
        let connection = Connection::open_with_flags(
            &path,
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_CREATE,
        )
        .with_context(|| format!("could not open database {}", path.display()))?;
        connection.busy_timeout(Duration::from_secs(5))?;
        connection.pragma_update(None, "foreign_keys", "ON")?;
        connection.pragma_update(None, "journal_mode", "WAL")?;
        Self::migrate(&connection)?;
        Ok(Self { connection, path })
    }

    pub fn open_default() -> Result<Self> {
        Self::open(default_path()?)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn connection(&self) -> &Connection {
        &self.connection
    }

    fn migrate(connection: &Connection) -> Result<()> {
        let version: i64 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
        if version > SCHEMA_VERSION {
            anyhow::bail!(
                "database schema version {version} is newer than supported version {SCHEMA_VERSION}"
            );
        }
        if version == 0 {
            let transaction = connection.unchecked_transaction()?;
            transaction.execute_batch(
                "CREATE TABLE monitor_sessions (
                    id INTEGER PRIMARY KEY,
                    started_at TEXT NOT NULL,
                    ended_at TEXT,
                    label TEXT
                );
                CREATE TABLE monitor_samples (
                    id INTEGER PRIMARY KEY,
                    session_id INTEGER NOT NULL REFERENCES monitor_sessions(id) ON DELETE CASCADE,
                    captured_at TEXT NOT NULL,
                    gpu_identity TEXT,
                    cpu_total REAL NOT NULL,
                    cpu_max_core REAL NOT NULL,
                    gpu_util REAL,
                    vram_pct REAL,
                    ram_pct REAL NOT NULL,
                    swap_used_mb REAL NOT NULL,
                    disk_busy_pct REAL,
                    disk_mb_s REAL NOT NULL,
                    cpu_temp REAL
                );
                CREATE INDEX monitor_samples_session_time ON monitor_samples(session_id, captured_at);
                CREATE TABLE steam_cache (
                    app_id INTEGER PRIMARY KEY,
                    name TEXT NOT NULL,
                    payload_json TEXT NOT NULL,
                    fetched_at TEXT NOT NULL,
                    refresh_error TEXT
                );
                CREATE TABLE benchmark_observations (
                    id INTEGER PRIMARY KEY,
                    game_id TEXT NOT NULL,
                    game_name TEXT NOT NULL,
                    cpu_model TEXT NOT NULL,
                    gpu_model TEXT NOT NULL,
                    resolution_width INTEGER NOT NULL,
                    resolution_height INTEGER NOT NULL,
                    preset TEXT NOT NULL,
                    upscaler TEXT NOT NULL,
                    upscaler_mode TEXT NOT NULL,
                    fps_average REAL NOT NULL,
                    fps_low REAL,
                    captured_at TEXT NOT NULL,
                    source_name TEXT NOT NULL,
                    source_url TEXT,
                    driver_version TEXT,
                    import_key TEXT NOT NULL,
                    UNIQUE(import_key)
                );
                CREATE INDEX benchmark_game_hardware ON benchmark_observations(game_id, gpu_model, resolution_width, resolution_height);
                CREATE TABLE game_profiles (
                    game_id TEXT PRIMARY KEY,
                    game_name TEXT NOT NULL,
                    gpu_identity TEXT,
                    resolution_width INTEGER NOT NULL DEFAULT 1920,
                    resolution_height INTEGER NOT NULL DEFAULT 1080,
                    preset TEXT NOT NULL DEFAULT 'High',
                    upscaler TEXT NOT NULL DEFAULT 'Off',
                    upscaler_mode TEXT NOT NULL DEFAULT 'Native'
                );
                CREATE TABLE app_preferences (
                    key TEXT PRIMARY KEY,
                    value TEXT NOT NULL
                );",
            )?;
            transaction.pragma_update(None, "user_version", SCHEMA_VERSION)?;
            transaction.commit()?;
        }
        Ok(())
    }
}

pub fn default_path() -> Result<PathBuf> {
    let data_dir = if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else if cfg!(target_os = "macos") {
        std::env::var_os("HOME").map(|home| PathBuf::from(home).join("Library/Application Support"))
    } else {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share"))
            })
    }
    .context("could not find the user data directory")?;
    Ok(data_dir.join("gologah").join("gologah.sqlite3"))
}

#[cfg(test)]
mod tests {
    use super::Storage;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_database() -> std::path::PathBuf {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!(
            "gologah-storage-{}-{unique}.sqlite3",
            std::process::id()
        ))
    }

    #[test]
    fn creates_schema_and_reopens_existing_database() {
        let path = temp_database();
        {
            let storage = Storage::open(&path).unwrap();
            let version: i64 = storage
                .connection()
                .pragma_query_value(None, "user_version", |row| row.get(0))
                .unwrap();
            assert_eq!(version, 1);
            let tables: i64 = storage.connection().query_row(
                "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name IN ('monitor_samples', 'steam_cache', 'benchmark_observations', 'game_profiles')",
                [],
                |row| row.get(0),
            ).unwrap();
            assert_eq!(tables, 4);
        }
        let storage = Storage::open(&path).unwrap();
        let version: i64 = storage
            .connection()
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap();
        assert_eq!(version, 1);
        drop(storage);
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(path.with_extension("sqlite3-wal"));
        let _ = std::fs::remove_file(path.with_extension("sqlite3-shm"));
    }

    #[test]
    fn rejects_newer_schema_versions() {
        let path = temp_database();
        let connection = rusqlite::Connection::open(&path).unwrap();
        connection.pragma_update(None, "user_version", 99).unwrap();
        drop(connection);
        assert!(Storage::open(&path).is_err());
        let _ = std::fs::remove_file(path);
    }
}
