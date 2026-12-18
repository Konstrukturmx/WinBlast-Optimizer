//! SQLite-backed transactional state ledger.
//!
//! Records every mutation performed by the executor so that individual tweaks
//! can be rolled back without a full System Restore.

use chrono::{DateTime, Utc};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

/// A single recorded change in the state ledger.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LedgerEntry {
    /// Auto-incremented row ID.
    pub id: i64,
    /// The tweak ID that caused this change.
    pub tweak_id: String,
    /// Type of action (e.g., "RegistryDword", "ServiceState").
    pub action_type: String,
    /// Serialised original value before the change.
    pub original_value: String,
    /// Serialised new value after the change.
    pub new_value: String,
    /// UTC timestamp of when the change was applied.
    pub timestamp: DateTime<Utc>,
    /// Whether this entry has been rolled back.
    pub rolled_back: bool,
}

impl LedgerEntry {
    /// Return `true` when this ledger entry represents an action that can be undone automatically.
    #[inline]
    pub fn is_reversible(&self) -> bool {
        is_reversible_action(&self.action_type)
    }
}

/// Zero-allocation, borrowed view of a ledger record directly over SQLite row memory buffers.
#[derive(Debug, Clone, Copy)]
pub struct LedgerEntryView<'a> {
    /// Auto-incremented row ID.
    pub id: i64,
    /// The tweak ID that caused this change.
    pub tweak_id: &'a str,
    /// Type of action (e.g., "RegistryDword", "ServiceState").
    pub action_type: &'a str,
    /// Serialised original value before the change.
    pub original_value: &'a str,
    /// Serialised new value after the change.
    pub new_value: &'a str,
    /// RFC 3339 timestamp string borrowed directly from the row buffer.
    pub timestamp_str: &'a str,
    /// Whether this entry has been rolled back.
    pub rolled_back: bool,
}

impl<'a> LedgerEntryView<'a> {
    /// Return `true` when this ledger entry represents an action that can be undone automatically.
    #[inline]
    pub fn is_reversible(&self) -> bool {
        is_reversible_action(self.action_type)
    }

    /// Parse the borrowed RFC 3339 timestamp string into `DateTime<Utc>`.
    #[inline]
    pub fn parse_timestamp(&self) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(self.timestamp_str)
            .map(|dt| dt.with_timezone(&Utc))
            .unwrap_or_else(|_| Utc::now())
    }

    /// Materialize an owned `LedgerEntry` from this borrowed view.
    pub fn to_owned(&self) -> LedgerEntry {
        LedgerEntry {
            id: self.id,
            tweak_id: self.tweak_id.to_string(),
            action_type: self.action_type.to_string(),
            original_value: self.original_value.to_string(),
            new_value: self.new_value.to_string(),
            timestamp: self.parse_timestamp(),
            rolled_back: self.rolled_back,
        }
    }
}

/// Check if an action type represents a reversible change.
#[inline]
pub fn is_reversible_action(action_type: &str) -> bool {
    let raw = action_type.strip_prefix("Revert:").unwrap_or(action_type);
    let kind = raw.split(':').next().unwrap_or("");
    !matches!(
        kind,
        "CleanTargets" | "DiskCleanup" | "AppXBatch" | "App" | "AppXPackage" | "Startup"
    )
}

/// Facts recorded with each change since ledger version 3 (2.0). Rows written by 1.x have none.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LedgerMeta {
    /// Windows build the change was made on.
    pub windows_build: Option<u32>,
    /// [`crate::core::risk::catalog_version`] of the program that made it.
    pub catalog_version: Option<String>,
    /// Changes made by one click share a batch id.
    pub batch_id: Option<String>,
    /// What reading the value back right after the change showed.
    pub readback: Option<Readback>,
}

/// Result of reading a changed value back from Windows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Readback {
    /// Windows reports the new value.
    Matches,
    /// Windows reports something else (what it reported).
    Differs(String),
}

impl Readback {
    fn to_column(&self) -> String {
        match self {
            Readback::Matches => "match".into(),
            Readback::Differs(v) => format!("differs:{v}"),
        }
    }

    fn from_column(s: &str) -> Option<Self> {
        match s {
            "match" => Some(Readback::Matches),
            _ => s.strip_prefix("differs:").map(|v| Readback::Differs(v.to_string())),
        }
    }
}

thread_local! {
    /// Batch of the changes this thread is making ([`StateLedger::in_batch`]).
    static BATCH: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

/// A recorded system performance and utilization baseline for before/after comparison.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemBaseline {
    pub id: i64,
    pub captured_at: DateTime<Utc>,
    pub total_ram_mb: u64,
    pub used_ram_mb: u64,
    pub process_count: usize,
    pub thread_count: usize,
    pub timer_resolution_ns: u64,
    pub optimized_count: usize,
    pub label: String,
}

/// SQLite-backed ledger that records and can undo system mutations.
pub struct StateLedger {
    conn: Connection,
}

impl StateLedger {
    /// Open (or create) the SQLite ledger database at the given path.
    pub fn new(db_path: &std::path::Path) -> crate::core::error::Result<Self> {
        if let Some(parent) = db_path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        let conn = Connection::open(db_path)?;
        Self::init_conn(conn, true)
    }

    /// Create an ephemeral in-memory SQLite ledger for isolated automated tests.
    pub fn in_memory() -> crate::core::error::Result<Self> {
        let conn = Connection::open_in_memory()?;
        Self::init_conn(conn, false)
    }

    fn init_conn(conn: Connection, enable_wal: bool) -> crate::core::error::Result<Self> {
        conn.busy_timeout(std::time::Duration::from_secs(5))?;
        if enable_wal {
            // FULL: a committed row survives power loss (NORMAL could drop the last rows).
            conn.execute_batch(
                "PRAGMA journal_mode = WAL;
                PRAGMA synchronous = FULL;",
            )?;
        }
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS ledger (
                id            INTEGER PRIMARY KEY AUTOINCREMENT,
                tweak_id      TEXT    NOT NULL,
                action_type   TEXT    NOT NULL,
                original_value TEXT   NOT NULL,
                new_value     TEXT    NOT NULL,
                timestamp     TEXT    NOT NULL,
                rolled_back   INTEGER NOT NULL DEFAULT 0
            );
            CREATE TABLE IF NOT EXISTS baselines (
                id                  INTEGER PRIMARY KEY AUTOINCREMENT,
                captured_at         TEXT    NOT NULL,
                total_ram_mb        INTEGER NOT NULL,
                used_ram_mb         INTEGER NOT NULL,
                process_count       INTEGER NOT NULL,
                thread_count        INTEGER NOT NULL,
                timer_resolution_ns INTEGER NOT NULL,
                optimized_count     INTEGER NOT NULL,
                label               TEXT    NOT NULL
            );",
        )?;
        Self::migrate(&conn)?;
        Ok(Self { conn })
    }

    /// Schema version written to `PRAGMA user_version`. 3 (2.0) adds the Windows build, the
    /// catalog version, the batch id and the read-back result; older rows keep them empty.
    pub const SCHEMA_VERSION: i64 = 3;

    /// Run `f` with every change this thread records sharing one new batch id; returns the id and
    /// `f`'s result. Nested calls join the outer batch.
    pub fn in_batch<R>(f: impl FnOnce() -> R) -> (String, R) {
        let outer = BATCH.with(|b| b.borrow().clone());
        if let Some(id) = outer {
            return (id, f());
        }
        let id = uuid::Uuid::new_v4().to_string();
        BATCH.with(|b| *b.borrow_mut() = Some(id.clone()));
        struct Reset;
        impl Drop for Reset {
            fn drop(&mut self) {
                BATCH.with(|b| *b.borrow_mut() = None);
            }
        }
        let _reset = Reset;
        (id, f())
    }

    fn current_batch() -> Option<String> {
        BATCH.with(|b| b.borrow().clone())
    }

    /// Record what reading the value back after change `entry_id` showed.
    pub fn set_readback(&self, entry_id: i64, readback: &Readback) -> crate::core::error::Result<()> {
        self.conn.execute(
            "UPDATE ledger SET readback = ?2 WHERE id = ?1",
            params![entry_id, readback.to_column()],
        )?;
        Ok(())
    }

    /// The version 3 facts of one row (`None` when the row does not exist).
    pub fn entry_meta(&self, entry_id: i64) -> crate::core::error::Result<Option<LedgerMeta>> {
        let mut stmt = self.conn.prepare(
            "SELECT windows_build, catalog_version, batch_id, readback FROM ledger WHERE id = ?1",
        )?;
        let mut rows = stmt.query(params![entry_id])?;
        let Some(row) = rows.next()? else { return Ok(None) };
        Ok(Some(LedgerMeta {
            windows_build: row.get::<_, Option<i64>>(0)?.and_then(|b| u32::try_from(b).ok()),
            catalog_version: row.get(1)?,
            batch_id: row.get(2)?,
            readback: row.get::<_, Option<String>>(3)?.as_deref().and_then(Readback::from_column),
        }))
    }

    /// Ids of the tweaks the history says are in effect: at least one committed change that was
    /// not undone. Used by the Settings Guard.
    pub fn active_tweak_ids(&self) -> crate::core::error::Result<std::collections::BTreeSet<String>> {
        let mut stmt = self
            .conn
            .prepare("SELECT DISTINCT tweak_id FROM ledger WHERE rolled_back = 0 AND committed != 0")?;
        let ids = stmt.query_map([], |r| r.get(0))?.collect::<std::result::Result<_, _>>()?;
        Ok(ids)
    }

    /// Ids of the rows of one batch, oldest first.
    pub fn batch_entries(&self, batch_id: &str) -> crate::core::error::Result<Vec<i64>> {
        let mut stmt = self.conn.prepare("SELECT id FROM ledger WHERE batch_id = ?1 ORDER BY id")?;
        let ids = stmt.query_map(params![batch_id], |r| r.get(0))?.collect::<std::result::Result<Vec<i64>, _>>()?;
        Ok(ids)
    }

    /// Windows build and catalog version written with each new row.
    fn context() -> (Option<i64>, &'static str) {
        (crate::core::os_detect::WindowsInfo::current_build().map(i64::from), crate::core::risk::catalog_version())
    }

    /// Bring an existing ledger up to [`Self::SCHEMA_VERSION`] and refuse foreign tables, so a
    /// file that only looks like a ledger never accepts writes it cannot read back (F-11).
    fn migrate(conn: &Connection) -> crate::core::error::Result<()> {
        let mut cols: Vec<String> = Vec::new();
        {
            let mut stmt = conn.prepare("PRAGMA table_info(ledger)")?;
            let mut rows = stmt.query([])?;
            while let Some(row) = rows.next()? {
                cols.push(row.get::<_, String>(1)?);
            }
        }
        const REQUIRED: [&str; 7] = [
            "id",
            "tweak_id",
            "action_type",
            "original_value",
            "new_value",
            "timestamp",
            "rolled_back",
        ];
        if let Some(missing) = REQUIRED.iter().find(|c| !cols.iter().any(|have| have == *c)) {
            return Err(crate::core::error::WinBlastError::Backup(format!(
                "the ledger file has an unknown layout (column '{missing}' is missing)"
            )));
        }
        if !cols.iter().any(|c| c == "committed") {
            conn.execute_batch("ALTER TABLE ledger ADD COLUMN committed INTEGER NOT NULL DEFAULT 1;")?;
        }
        // Version 3: nullable, so every 1.x row stays valid and undoable as it is.
        for (col, ty) in [("windows_build", "INTEGER"), ("catalog_version", "TEXT"), ("batch_id", "TEXT"), ("readback", "TEXT")] {
            if !cols.iter().any(|c| c == col) {
                conn.execute_batch(&format!("ALTER TABLE ledger ADD COLUMN {col} {ty};"))?;
            }
        }
        conn.execute_batch(&format!(
            "CREATE INDEX IF NOT EXISTS idx_ledger_batch ON ledger (batch_id);
             CREATE INDEX IF NOT EXISTS idx_ledger_tweak ON ledger (tweak_id, id);
             CREATE INDEX IF NOT EXISTS idx_ledger_rolled_back ON ledger (rolled_back);
             PRAGMA user_version = {};",
            Self::SCHEMA_VERSION
        ))?;
        Ok(())
    }

    /// Write-ahead step 1: record a change **before** it is made (`committed = 0`). If the app
    /// dies before [`Self::commit_change`], the row is still there and can be undone.
    pub fn begin_change(
        &self,
        tweak_id: &str,
        action_type: &str,
        original_value: &str,
        new_value: &str,
    ) -> crate::core::error::Result<i64> {
        let now = Utc::now().to_rfc3339();
        let (build, catalog) = Self::context();
        self.conn.execute(
            "INSERT INTO ledger (tweak_id, action_type, original_value, new_value, timestamp, committed,
                                 windows_build, catalog_version, batch_id)
             VALUES (?1, ?2, ?3, ?4, ?5, 0, ?6, ?7, ?8)",
            params![tweak_id, action_type, original_value, new_value, now, build, catalog, Self::current_batch()],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// Write-ahead step 2: the change was made.
    pub fn commit_change(&self, entry_id: i64) -> crate::core::error::Result<()> {
        self.conn
            .execute("UPDATE ledger SET committed = 1 WHERE id = ?1", params![entry_id])?;
        Ok(())
    }

    /// Remove a write-ahead row whose change was skipped before anything was written.
    pub fn discard_change(&self, entry_id: i64) -> crate::core::error::Result<()> {
        self.conn
            .execute("DELETE FROM ledger WHERE id = ?1 AND committed = 0", params![entry_id])?;
        Ok(())
    }

    /// Rows whose change was started but never confirmed (the app stopped mid-change). They
    /// are kept as undoable entries — restoring a value that was never changed is harmless —
    /// and marked committed. Returns how many there were, so the UI can say so.
    pub fn reconcile_pending(&self) -> crate::core::error::Result<usize> {
        let n = self
            .conn
            .execute("UPDATE ledger SET committed = 1 WHERE committed = 0", [])?;
        Ok(n)
    }

    /// Id of the newest row (0 = empty).
    pub fn last_id(&self) -> crate::core::error::Result<i64> {
        Ok(self.conn.query_row("SELECT COALESCE(MAX(id), 0) FROM ledger", [], |r| r.get(0))?)
    }

    /// Number of rows still waiting for [`Self::commit_change`].
    pub fn pending_count(&self) -> crate::core::error::Result<usize> {
        let n: i64 = self
            .conn
            .query_row("SELECT COUNT(1) FROM ledger WHERE committed = 0", [], |r| r.get(0))?;
        Ok(n.max(0) as usize)
    }

    /// Record a single mutation in the ledger.
    pub fn record_change(
        &self,
        tweak_id: &str,
        action_type: &str,
        original_value: &str,
        new_value: &str,
    ) -> crate::core::error::Result<i64> {
        let now = Utc::now().to_rfc3339();
        let (build, catalog) = Self::context();
        self.conn.execute(
            "INSERT INTO ledger (tweak_id, action_type, original_value, new_value, timestamp,
                                 windows_build, catalog_version, batch_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![tweak_id, action_type, original_value, new_value, now, build, catalog, Self::current_batch()],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// Return the total count of entries recorded in the state ledger without allocating heap strings.
    pub fn count_history(&self) -> crate::core::error::Result<usize> {
        let count: i64 = self
            .conn
            .query_row("SELECT COUNT(1) FROM ledger", [], |r| r.get(0))?;
        Ok(count.max(0) as usize)
    }

    /// Zero-copy iterator over state ledger entries, invoking `callback` with borrowed row views.
    ///
    /// Stops iterating when `callback` returns `false`.
    pub fn for_each_history<F>(&self, mut callback: F) -> crate::core::error::Result<()>
    where
        F: FnMut(LedgerEntryView<'_>) -> bool,
    {
        let mut stmt = self.conn.prepare(
            "SELECT id, tweak_id, action_type, original_value, new_value, timestamp, rolled_back
             FROM ledger ORDER BY id DESC",
        )?;
        let mut rows = stmt.query([])?;
        while let Some(row) = rows.next()? {
            let view = LedgerEntryView {
                id: row.get(0)?,
                tweak_id: row.get_ref(1)?.as_str()?,
                action_type: row.get_ref(2)?.as_str()?,
                original_value: row.get_ref(3)?.as_str()?,
                new_value: row.get_ref(4)?.as_str()?,
                timestamp_str: row.get_ref(5)?.as_str()?,
                rolled_back: row.get::<_, i32>(6)? != 0,
            };
            if !callback(view) {
                break;
            }
        }
        Ok(())
    }

    /// Zero-copy iterator over state ledger entries filtered by `tweak_id`, invoking `callback` with borrowed row views.
    ///
    /// Stops iterating when `callback` returns `false`.
    pub fn for_each_history_by_tweak<F>(
        &self,
        tweak_id: &str,
        mut callback: F,
    ) -> crate::core::error::Result<()>
    where
        F: FnMut(LedgerEntryView<'_>) -> bool,
    {
        let mut stmt = self.conn.prepare(
            "SELECT id, tweak_id, action_type, original_value, new_value, timestamp, rolled_back
             FROM ledger WHERE tweak_id = ?1 ORDER BY id DESC",
        )?;
        let mut rows = stmt.query(params![tweak_id])?;
        while let Some(row) = rows.next()? {
            let view = LedgerEntryView {
                id: row.get(0)?,
                tweak_id: row.get_ref(1)?.as_str()?,
                action_type: row.get_ref(2)?.as_str()?,
                original_value: row.get_ref(3)?.as_str()?,
                new_value: row.get_ref(4)?.as_str()?,
                timestamp_str: row.get_ref(5)?.as_str()?,
                rolled_back: row.get::<_, i32>(6)? != 0,
            };
            if !callback(view) {
                break;
            }
        }
        Ok(())
    }

    /// Fast lookup for the latest active (unrolled) mutation recorded for a specific tweak ID.
    pub fn find_latest_unrolled_by_tweak(
        &self,
        tweak_id: &str,
    ) -> crate::core::error::Result<Option<LedgerEntry>> {
        let mut latest = None;
        self.for_each_history_by_tweak(tweak_id, |view| {
            if !view.rolled_back {
                latest = Some(view.to_owned());
                false
            } else {
                true
            }
        })?;
        Ok(latest)
    }

    /// One page of history, newest first (D3: the UI reads a bounded page, never the whole table).
    pub fn history_page(&self, limit: usize, offset: usize) -> crate::core::error::Result<Vec<LedgerEntry>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, tweak_id, action_type, original_value, new_value, timestamp, rolled_back
             FROM ledger ORDER BY id DESC LIMIT ?1 OFFSET ?2",
        )?;
        let mut rows = stmt.query(params![limit as i64, offset as i64])?;
        let mut out = Vec::with_capacity(limit.min(1024));
        while let Some(row) = rows.next()? {
            let view = LedgerEntryView {
                id: row.get(0)?,
                tweak_id: row.get_ref(1)?.as_str()?,
                action_type: row.get_ref(2)?.as_str()?,
                original_value: row.get_ref(3)?.as_str()?,
                new_value: row.get_ref(4)?.as_str()?,
                timestamp_str: row.get_ref(5)?.as_str()?,
                rolled_back: row.get::<_, i32>(6)? != 0,
            };
            out.push(view.to_owned());
        }
        Ok(out)
    }

    /// Number of changes that have not been rolled back.
    pub fn count_active(&self) -> crate::core::error::Result<usize> {
        let n: i64 = self
            .conn
            .query_row("SELECT COUNT(1) FROM ledger WHERE rolled_back = 0", [], |r| r.get(0))?;
        Ok(n.max(0) as usize)
    }

    /// Retrieve the full change history, newest first.
    pub fn get_history(&self) -> crate::core::error::Result<Vec<LedgerEntry>> {
        let count = self.count_history().unwrap_or(0);
        let mut entries = Vec::with_capacity(count);
        self.for_each_history(|view| {
            entries.push(view.to_owned());
            true
        })?;
        Ok(entries)
    }

    /// Mark a ledger entry as rolled back.
    ///
    /// The caller is responsible for actually reverting the system state;
    /// this method only updates the ledger record.
    pub fn rollback_entry(&self, entry_id: i64) -> crate::core::error::Result<()> {
        self.conn.execute(
            "UPDATE ledger SET rolled_back = 1 WHERE id = ?1",
            params![entry_id],
        )?;
        Ok(())
    }

    /// Clear the records that are done: undone changes and those that cannot be undone. Records
    /// of active changes hold the user's original values and are kept.
    ///
    /// One statement in one transaction (one sync under `synchronous = FULL`). The kind test is
    /// [`is_reversible_action`] in SQL: one case-sensitive `Revert:` prefix is dropped, and the
    /// kind is the text before the first `:`.
    pub fn clear_history(&self) -> crate::core::error::Result<()> {
        const RAW: &str = "(CASE WHEN substr(action_type, 1, 7) = 'Revert:' \
                           THEN substr(action_type, 8) ELSE action_type END)";
        let sql = format!(
            "DELETE FROM ledger WHERE rolled_back != 0 OR \
             (CASE WHEN instr({RAW}, ':') > 0 THEN substr({RAW}, 1, instr({RAW}, ':') - 1) \
              ELSE {RAW} END) \
             IN ('CleanTargets', 'DiskCleanup', 'AppXBatch', 'App', 'AppXPackage', 'Startup')"
        );
        let tx = self.conn.unchecked_transaction()?;
        tx.execute(&sql, [])?;
        tx.commit()?;
        Ok(())
    }

    /// One row by id, read fresh from the database (`None` when it is not there).
    pub fn get_entry(&self, entry_id: i64) -> crate::core::error::Result<Option<LedgerEntry>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, tweak_id, action_type, original_value, new_value, timestamp, rolled_back
             FROM ledger WHERE id = ?1",
        )?;
        let mut rows = stmt.query(params![entry_id])?;
        let Some(row) = rows.next()? else {
            return Ok(None);
        };
        let view = LedgerEntryView {
            id: row.get(0)?,
            tweak_id: row.get_ref(1)?.as_str()?,
            action_type: row.get_ref(2)?.as_str()?,
            original_value: row.get_ref(3)?.as_str()?,
            new_value: row.get_ref(4)?.as_str()?,
            timestamp_str: row.get_ref(5)?.as_str()?,
            rolled_back: row.get::<_, i32>(6)? != 0,
        };
        Ok(Some(view.to_owned()))
    }

    /// Record a system baseline for before/after comparison.
    #[allow(clippy::too_many_arguments)]
    pub fn save_baseline(
        &self,
        total_ram_mb: u64,
        used_ram_mb: u64,
        process_count: usize,
        thread_count: usize,
        timer_resolution_ns: u64,
        optimized_count: usize,
        label: &str,
    ) -> crate::core::error::Result<i64> {
        let now = Utc::now().to_rfc3339();
        self.conn.execute(
            "INSERT INTO baselines (
                captured_at, total_ram_mb, used_ram_mb, process_count, thread_count,
                timer_resolution_ns, optimized_count, label
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                now,
                total_ram_mb as i64,
                used_ram_mb as i64,
                process_count as i64,
                thread_count as i64,
                timer_resolution_ns as i64,
                optimized_count as i64,
                label,
            ],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// Clear all previous baselines and capture a fresh new initial baseline.
    #[allow(clippy::too_many_arguments)]
    pub fn reset_baseline(
        &self,
        total_ram_mb: u64,
        used_ram_mb: u64,
        process_count: usize,
        thread_count: usize,
        timer_resolution_ns: u64,
        optimized_count: usize,
        label: &str,
    ) -> crate::core::error::Result<i64> {
        // One transaction: a failed insert must not leave the user with no baseline at all.
        let tx = self.conn.unchecked_transaction()?;
        tx.execute("DELETE FROM baselines", [])?;
        let id = self.save_baseline(
            total_ram_mb,
            used_ram_mb,
            process_count,
            thread_count,
            timer_resolution_ns,
            optimized_count,
            label,
        )?;
        tx.commit()?;
        Ok(id)
    }

    /// Retrieve the initial (first recorded) baseline.
    pub fn get_initial_baseline(&self) -> crate::core::error::Result<Option<SystemBaseline>> {
        self.query_single_baseline("SELECT id, captured_at, total_ram_mb, used_ram_mb, process_count, thread_count, timer_resolution_ns, optimized_count, label FROM baselines ORDER BY id ASC LIMIT 1")
    }

    /// Retrieve the latest recorded baseline.
    pub fn get_latest_baseline(&self) -> crate::core::error::Result<Option<SystemBaseline>> {
        self.query_single_baseline("SELECT id, captured_at, total_ram_mb, used_ram_mb, process_count, thread_count, timer_resolution_ns, optimized_count, label FROM baselines ORDER BY id DESC LIMIT 1")
    }

    fn query_single_baseline(
        &self,
        sql: &str,
    ) -> crate::core::error::Result<Option<SystemBaseline>> {
        let mut stmt = self.conn.prepare(sql)?;
        let mut rows = stmt.query_map([], |row| {
            let ts_str: String = row.get(1)?;
            let captured_at = DateTime::parse_from_rfc3339(&ts_str)
                .map(|dt| dt.with_timezone(&Utc))
                .unwrap_or_else(|_| Utc::now());
            Ok(SystemBaseline {
                id: row.get(0)?,
                captured_at,
                total_ram_mb: row.get::<_, i64>(2)?.max(0) as u64,
                used_ram_mb: row.get::<_, i64>(3)?.max(0) as u64,
                process_count: row.get::<_, i64>(4)?.max(0) as usize,
                thread_count: row.get::<_, i64>(5)?.max(0) as usize,
                timer_resolution_ns: row.get::<_, i64>(6)?.max(0) as u64,
                optimized_count: row.get::<_, i64>(7)?.max(0) as usize,
                label: row.get(8)?,
            })
        })?;

        if let Some(first) = rows.next() {
            Ok(Some(first?))
        } else {
            Ok(None)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A version 2 file (1.7.0 to 1.9.4 wrote this layout) opens as version 3, keeps its rows and
    /// their values exactly, and new rows carry the new facts.
    #[test]
    fn a_version_2_ledger_is_upgraded_in_place_and_keeps_every_row() {
        let dir = std::env::temp_dir().join(format!("wb0-ledger-v2-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("winblast0_ledger.db");
        {
            let c = Connection::open(&path).unwrap();
            c.execute_batch(
                "CREATE TABLE ledger (
                    id INTEGER PRIMARY KEY AUTOINCREMENT, tweak_id TEXT NOT NULL, action_type TEXT NOT NULL,
                    original_value TEXT NOT NULL, new_value TEXT NOT NULL, timestamp TEXT NOT NULL,
                    rolled_back INTEGER NOT NULL DEFAULT 0, committed INTEGER NOT NULL DEFAULT 1);
                 INSERT INTO ledger (tweak_id, action_type, original_value, new_value, timestamp)
                    VALUES ('t1', 'RegistryDword', '{\"v\":\"a\\\\b\"}', '1', '2026-11-25T10:00:00+00:00');
                 PRAGMA user_version = 2;",
            )
            .unwrap();
        }
        let ledger = StateLedger::new(&path).unwrap();
        let v: i64 = ledger.conn.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
        assert_eq!(v, 3);
        let old = ledger.get_history().unwrap();
        assert_eq!(old.len(), 1);
        assert_eq!(old[0].original_value, r#"{"v":"a\\b"}"#);
        assert_eq!(ledger.entry_meta(old[0].id).unwrap(), Some(LedgerMeta::default()), "1.x rows have no facts");
        let (batch, id) = StateLedger::in_batch(|| ledger.record_change("t2", "RegistryDword", "0", "1").unwrap());
        let meta = ledger.entry_meta(id).unwrap().unwrap();
        assert_eq!(meta.batch_id.as_deref(), Some(batch.as_str()));
        assert_eq!(meta.catalog_version.as_deref(), Some(crate::core::risk::catalog_version()));
        assert!(meta.windows_build.is_some_and(|b| b > 10_000));
        drop(ledger);
        // Opening again changes nothing.
        let ledger = StateLedger::new(&path).unwrap();
        assert_eq!(ledger.get_history().unwrap().len(), 2);
        drop(ledger);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn one_batch_groups_its_rows_and_ends_with_the_call() {
        let ledger = StateLedger::in_memory().unwrap();
        let (batch, ids) = StateLedger::in_batch(|| {
            let a = ledger.begin_change("a", "RegistryDword", "0", "1").unwrap();
            ledger.commit_change(a).unwrap();
            // A nested call joins the outer batch.
            let (inner, b) = StateLedger::in_batch(|| ledger.record_change("b", "RegistryDword", "0", "1").unwrap());
            (a, b, inner)
        });
        assert_eq!(ids.2, batch);
        assert_eq!(ledger.batch_entries(&batch).unwrap(), vec![ids.0, ids.1]);
        let after = ledger.record_change("c", "RegistryDword", "0", "1").unwrap();
        assert_eq!(ledger.entry_meta(after).unwrap().unwrap().batch_id, None);
    }

    #[test]
    fn readback_is_stored_and_read_exactly() {
        let ledger = StateLedger::in_memory().unwrap();
        let a = ledger.record_change("a", "RegistryDword", "0", "1").unwrap();
        let b = ledger.record_change("b", "RegistryDword", "0", "1").unwrap();
        ledger.set_readback(a, &Readback::Matches).unwrap();
        ledger.set_readback(b, &Readback::Differs("0x0 (policy wins)".into())).unwrap();
        assert_eq!(ledger.entry_meta(a).unwrap().unwrap().readback, Some(Readback::Matches));
        assert_eq!(
            ledger.entry_meta(b).unwrap().unwrap().readback,
            Some(Readback::Differs("0x0 (policy wins)".into()))
        );
        assert_eq!(ledger.entry_meta(999).unwrap(), None);
    }

    #[test]
    fn test_ledger_crud() {
        let temp_dir = std::env::temp_dir();
        let db_path = temp_dir.join(format!("test_ledger_{}.db", uuid::Uuid::new_v4()));

        let ledger = StateLedger::new(&db_path).expect("Failed to create ledger");
        let entry_id = ledger
            .record_change("tweak_1", "RegistryDword", "2", "38")
            .expect("Failed to record change");

        let history = ledger.get_history().expect("Failed to get history");
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].id, entry_id);
        assert_eq!(history[0].tweak_id, "tweak_1");
        assert_eq!(history[0].original_value, "2");
        assert_eq!(history[0].new_value, "38");
        assert!(!history[0].rolled_back);

        ledger.rollback_entry(entry_id).expect("Failed to rollback");
        let updated_history = ledger.get_history().expect("Failed to get updated history");
        assert!(updated_history[0].rolled_back);

        // Test baseline CRUD
        let baseline_id = ledger
            .save_baseline(
                32768,
                8192,
                180,
                2400,
                15_625_000,
                0,
                "Initial Pre-Optimization",
            )
            .expect("Failed to save baseline");
        assert!(baseline_id > 0);

        let initial = ledger
            .get_initial_baseline()
            .expect("Failed to get initial baseline");
        assert!(initial.is_some());
        let b = initial.unwrap();
        assert_eq!(b.used_ram_mb, 8192);
        assert_eq!(b.process_count, 180);
        assert_eq!(b.label, "Initial Pre-Optimization");

        // Test baseline reset
        let reset_id = ledger
            .reset_baseline(
                32768,
                7168,
                160,
                2100,
                500_000,
                15,
                "Post-Optimization Baseline",
            )
            .expect("Failed to reset baseline");
        assert!(reset_id > 0);

        let new_initial = ledger
            .get_initial_baseline()
            .expect("Failed to get new baseline")
            .unwrap();
        assert_eq!(new_initial.used_ram_mb, 7168);
        assert_eq!(new_initial.process_count, 160);
        assert_eq!(new_initial.timer_resolution_ns, 500_000);
        assert_eq!(new_initial.optimized_count, 15);
        assert_eq!(new_initial.label, "Post-Optimization Baseline");

        // Test is_reversible coverage
        let e_appx = ledger
            .record_change(
                "appx",
                "AppXPackage:Microsoft.BingWeather_8wekyb3d8bbwe",
                "installed",
                "removed",
            )
            .unwrap();
        let e_startup = ledger
            .record_change("st", "Startup:OneDrive", "enabled", "disabled")
            .unwrap();
        let e_approved = ledger
            .record_change("sta", "StartupApproved:HKCU|Run|OneDrive", "true", "false")
            .unwrap();
        let hist = ledger.get_history().unwrap();
        assert!(!hist
            .iter()
            .find(|e| e.id == e_appx)
            .unwrap()
            .is_reversible());
        assert!(!hist
            .iter()
            .find(|e| e.id == e_startup)
            .unwrap()
            .is_reversible());
        assert!(hist
            .iter()
            .find(|e| e.id == e_approved)
            .unwrap()
            .is_reversible());

        // Test zero-copy methods
        assert_eq!(ledger.count_history().unwrap(), 4);
        let mut count = 0;
        let mut found_approved = false;
        ledger
            .for_each_history(|view| {
                count += 1;
                if view.tweak_id == "sta" {
                    found_approved = true;
                    assert!(view.is_reversible());
                    assert_eq!(view.original_value, "true");
                    assert_eq!(view.new_value, "false");
                }
                true
            })
            .unwrap();
        assert_eq!(count, 4);
        assert!(found_approved);

        let latest_sta = ledger.find_latest_unrolled_by_tweak("sta").unwrap();
        assert!(latest_sta.is_some());
        assert_eq!(latest_sta.unwrap().id, e_approved);

        let _ = std::fs::remove_file(db_path);
    }

    /// A failed insert during `reset_baseline` must leave the old baselines in place.
    #[test]
    fn reset_baseline_is_atomic() {
        let ledger = StateLedger::in_memory().unwrap();
        ledger.save_baseline(1, 1, 1, 1, 1, 1, "old").unwrap();
        ledger
            .conn
            .execute_batch(
                "CREATE TRIGGER fail_insert BEFORE INSERT ON baselines
                 BEGIN SELECT RAISE(ABORT, 'forced failure'); END;",
            )
            .unwrap();
        assert!(ledger.reset_baseline(2, 2, 2, 2, 2, 2, "new").is_err());
        let kept = ledger.get_initial_baseline().unwrap().expect("old baseline kept");
        assert_eq!(kept.label, "old");

        ledger.conn.execute_batch("DROP TRIGGER fail_insert;").unwrap();
        ledger.reset_baseline(2, 2, 2, 2, 2, 2, "new").unwrap();
        assert_eq!(ledger.get_initial_baseline().unwrap().unwrap().label, "new");
        assert_eq!(ledger.get_latest_baseline().unwrap().unwrap().label, "new");
    }

    /// The one-statement clear keeps exactly the rows `is_reversible_action` and `rolled_back`
    /// keep, including the odd prefixes and cases.
    #[test]
    fn clear_history_matches_rust_semantics() {
        let ledger = StateLedger::in_memory().unwrap();
        let kinds = [
            "RegistryValue:HKLM\\X|Y",
            "Revert:RegistryValue:HKLM\\X|Y",
            "CleanTargets:temp",
            "Revert:CleanTargets:temp",
            "DiskCleanup",
            "AppXBatch:a,b",
            "App:x",
            "AppXPackage:Foo_123",
            "Startup:Run|x",
            "StartupApproved:x",
            "appxpackage:lower",
            "revert:AppXPackage:x",
            "Revert:Revert:AppXPackage:x",
            "ServiceState:DiagTrack",
            "",
            "Rëgistry:ü",
        ];
        let mut ids = Vec::new();
        for (i, k) in kinds.iter().enumerate() {
            let id = ledger.record_change("t", k, "a", "b").unwrap();
            if i % 3 == 0 {
                ledger.rollback_entry(id).unwrap();
            }
            ids.push(id);
        }
        let expected: Vec<i64> = ledger
            .get_history()
            .unwrap()
            .into_iter()
            .filter(|e| !(e.rolled_back || !e.is_reversible()))
            .map(|e| e.id)
            .collect();
        ledger.clear_history().unwrap();
        let kept: Vec<i64> = ledger.get_history().unwrap().into_iter().map(|e| e.id).collect();
        assert_eq!(kept, expected);
        assert!(!kept.is_empty() && kept.len() < ids.len());
    }

    #[test]
    fn get_entry_reads_the_row_fresh() {
        let ledger = StateLedger::in_memory().unwrap();
        let id = ledger.record_change("t", "ServiceState:X", "3", "4").unwrap();
        assert!(!ledger.get_entry(id).unwrap().unwrap().rolled_back);
        ledger.rollback_entry(id).unwrap();
        assert!(ledger.get_entry(id).unwrap().unwrap().rolled_back);
        assert!(ledger.get_entry(id + 100).unwrap().is_none());
    }
}
