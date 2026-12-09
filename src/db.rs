use crate::model::{Execution, Workflow};
use anyhow::Result;
use rusqlite::{params, Connection, OptionalExtension};
use std::sync::Mutex;

pub struct Db {
    conn: Mutex<Connection>,
}

impl Db {
    pub fn open(path: &str) -> Result<Self> {
        let conn = Connection::open(path)?;
        conn.execute_batch(
            "PRAGMA journal_mode=WAL;
             CREATE TABLE IF NOT EXISTS workflows (
               id TEXT PRIMARY KEY, name TEXT NOT NULL, active INTEGER NOT NULL DEFAULT 0,
               data TEXT NOT NULL, created_at TEXT NOT NULL, updated_at TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS executions (
               id TEXT PRIMARY KEY, workflow_id TEXT NOT NULL, status TEXT NOT NULL,
               mode TEXT NOT NULL, started_at TEXT NOT NULL, duration_ms INTEGER NOT NULL,
               data TEXT NOT NULL);
             CREATE INDEX IF NOT EXISTS ix_exec_wf ON executions(workflow_id, started_at DESC);
             CREATE TABLE IF NOT EXISTS credentials (
               id TEXT PRIMARY KEY, name TEXT NOT NULL, type TEXT NOT NULL, data TEXT NOT NULL,
               created_at TEXT NOT NULL, updated_at TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS memory (
               id INTEGER PRIMARY KEY AUTOINCREMENT, session TEXT NOT NULL, role TEXT NOT NULL,
               content TEXT NOT NULL, created_at TEXT NOT NULL);
             CREATE INDEX IF NOT EXISTS ix_memory_session ON memory(session, id);
             CREATE TABLE IF NOT EXISTS settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS users (
               id TEXT PRIMARY KEY, email TEXT NOT NULL UNIQUE COLLATE NOCASE, name TEXT NOT NULL,
               password_hash TEXT NOT NULL, role TEXT NOT NULL, disabled INTEGER NOT NULL DEFAULT 0,
               created_at TEXT NOT NULL, last_login_at TEXT);
             CREATE TABLE IF NOT EXISTS sessions (
               token_hash TEXT PRIMARY KEY, user_id TEXT NOT NULL, created_at TEXT NOT NULL, expires_at TEXT NOT NULL);
             CREATE INDEX IF NOT EXISTS ix_sessions_user ON sessions(user_id);
             CREATE TABLE IF NOT EXISTS audit (
               id INTEGER PRIMARY KEY AUTOINCREMENT, at TEXT NOT NULL, user_id TEXT, user_email TEXT,
               action TEXT NOT NULL, target TEXT, detail TEXT, ip TEXT);
             CREATE INDEX IF NOT EXISTS ix_audit_at ON audit(id DESC);",
        )?;
        Ok(Self { conn: Mutex::new(conn) })
    }

    pub fn list_workflows(&self) -> Result<Vec<Workflow>> {
        let c = self.conn.lock().unwrap();
        let mut st = c.prepare("SELECT data FROM workflows ORDER BY updated_at DESC")?;
        let rows = st.query_map([], |r| r.get::<_, String>(0))?;
        Ok(rows.filter_map(|r| r.ok()).filter_map(|s| serde_json::from_str(&s).ok()).collect())
    }

    pub fn get_workflow(&self, id: &str) -> Result<Option<Workflow>> {
        let c = self.conn.lock().unwrap();
        let s: Option<String> = c
            .query_row("SELECT data FROM workflows WHERE id=?1", params![id], |r| r.get(0))
            .optional()?;
        Ok(s.and_then(|s| serde_json::from_str(&s).ok()))
    }

    pub fn save_workflow(&self, wf: &mut Workflow) -> Result<()> {
        let now = chrono::Utc::now().to_rfc3339();
        if wf.id.is_empty() {
            wf.id = uuid::Uuid::new_v4().to_string();
        }
        if wf.created_at.is_empty() {
            wf.created_at = now.clone();
        }
        wf.updated_at = now;
        let data = serde_json::to_string(wf)?;
        let c = self.conn.lock().unwrap();
        c.execute(
            "INSERT INTO workflows (id,name,active,data,created_at,updated_at) VALUES (?1,?2,?3,?4,?5,?6)
             ON CONFLICT(id) DO UPDATE SET name=?2, active=?3, data=?4, updated_at=?6",
            params![wf.id, wf.name, wf.active as i32, data, wf.created_at, wf.updated_at],
        )?;
        Ok(())
    }

    pub fn delete_workflow(&self, id: &str) -> Result<()> {
        let c = self.conn.lock().unwrap();
        c.execute("DELETE FROM workflows WHERE id=?1", params![id])?;
        c.execute("DELETE FROM executions WHERE workflow_id=?1", params![id])?;
        Ok(())
    }

    pub fn insert_execution(&self, ex: &Execution) -> Result<()> {
        let mut data = serde_json::to_string(ex)?;
        if data.len() > 2_000_000 {
            // Keep the database small: drop outputs for very large runs.
            let mut slim = ex.clone();
            for r in &mut slim.node_runs {
                r.output = serde_json::json!("(output too large to store)");
            }
            data = serde_json::to_string(&slim)?;
        }
        let c = self.conn.lock().unwrap();
        c.execute(
            "INSERT INTO executions (id,workflow_id,status,mode,started_at,duration_ms,data) VALUES (?1,?2,?3,?4,?5,?6,?7)",
            params![ex.id, ex.workflow_id, ex.status, ex.mode, ex.started_at, ex.duration_ms as i64, data],
        )?;
        // Retention: keep the latest 500 executions per workflow.
        c.execute(
            "DELETE FROM executions WHERE workflow_id=?1 AND id NOT IN
             (SELECT id FROM executions WHERE workflow_id=?1 ORDER BY started_at DESC LIMIT 500)",
            params![ex.workflow_id],
        )?;
        Ok(())
    }

    pub fn list_executions(&self, workflow_id: Option<&str>, limit: i64) -> Result<Vec<serde_json::Value>> {
        let c = self.conn.lock().unwrap();
        let sql = "SELECT id, workflow_id, status, mode, started_at, duration_ms FROM executions
                   WHERE (?1 IS NULL OR workflow_id=?1) ORDER BY started_at DESC LIMIT ?2";
        let mut st = c.prepare(sql)?;
        let rows = st.query_map(params![workflow_id, limit], |r| {
            Ok(serde_json::json!({
                "id": r.get::<_, String>(0)?, "workflowId": r.get::<_, String>(1)?,
                "status": r.get::<_, String>(2)?, "mode": r.get::<_, String>(3)?,
                "startedAt": r.get::<_, String>(4)?, "durationMs": r.get::<_, i64>(5)?
            }))
        })?;
        Ok(rows.filter_map(|r| r.ok()).collect())
    }

    pub fn get_execution(&self, id: &str) -> Result<Option<Execution>> {
        let c = self.conn.lock().unwrap();
        let s: Option<String> = c
            .query_row("SELECT data FROM executions WHERE id=?1", params![id], |r| r.get(0))
            .optional()?;
        Ok(s.and_then(|s| serde_json::from_str(&s).ok()))
    }

    // ---- credentials (data is encrypted by the vault before it gets here)
    pub fn list_credentials(&self) -> Result<Vec<serde_json::Value>> {
        let c = self.conn.lock().unwrap();
        let mut st = c.prepare("SELECT id,name,type,created_at,updated_at FROM credentials ORDER BY name")?;
        let rows = st.query_map([], |r| {
            Ok(serde_json::json!({ "id": r.get::<_, String>(0)?, "name": r.get::<_, String>(1)?,
                "type": r.get::<_, String>(2)?, "createdAt": r.get::<_, String>(3)?, "updatedAt": r.get::<_, String>(4)? }))
        })?;
        Ok(rows.filter_map(|r| r.ok()).collect())
    }

    /// Returns (name, type, encrypted data).
    pub fn get_credential(&self, id: &str) -> Result<Option<(String, String, String)>> {
        let c = self.conn.lock().unwrap();
        Ok(c.query_row("SELECT name,type,data FROM credentials WHERE id=?1", params![id], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })
        .optional()?)
    }

    pub fn save_credential(&self, id: &str, name: &str, ctype: &str, data: &str) -> Result<()> {
        let now = chrono::Utc::now().to_rfc3339();
        let c = self.conn.lock().unwrap();
        c.execute(
            "INSERT INTO credentials (id,name,type,data,created_at,updated_at) VALUES (?1,?2,?3,?4,?5,?5)
             ON CONFLICT(id) DO UPDATE SET name=?2, data=?4, updated_at=?5",
            params![id, name, ctype, data, now],
        )?;
        Ok(())
    }

    pub fn delete_credential(&self, id: &str) -> Result<()> {
        self.conn.lock().unwrap().execute("DELETE FROM credentials WHERE id=?1", params![id])?;
        Ok(())
    }

    // ---- agent memory
    pub fn memory_load(&self, session: &str, limit: i64) -> Result<Vec<(String, String)>> {
        let c = self.conn.lock().unwrap();
        let mut st = c.prepare(
            "SELECT role, content FROM (SELECT id, role, content FROM memory WHERE session=?1 ORDER BY id DESC LIMIT ?2) ORDER BY id ASC",
        )?;
        let rows = st.query_map(params![session, limit], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.filter_map(|r| r.ok()).collect())
    }

    pub fn memory_append(&self, session: &str, role: &str, content: &str) -> Result<()> {
        let c = self.conn.lock().unwrap();
        c.execute(
            "INSERT INTO memory (session, role, content, created_at) VALUES (?1,?2,?3,?4)",
            params![session, role, content, chrono::Utc::now().to_rfc3339()],
        )?;
        Ok(())
    }

    // ---------- users & sessions

    pub fn count_users(&self) -> Result<i64> {
        Ok(self.conn.lock().unwrap().query_row("SELECT COUNT(*) FROM users", [], |r| r.get(0))?)
    }

    fn user_row(r: &rusqlite::Row) -> rusqlite::Result<crate::auth::User> {
        Ok(crate::auth::User {
            id: r.get(0)?, email: r.get(1)?, name: r.get(2)?, role: r.get(3)?,
            disabled: r.get::<_, i64>(4)? != 0, created_at: r.get(5)?, last_login_at: r.get(6)?,
        })
    }

    pub fn create_user(&self, u: &crate::auth::User, password_hash: &str) -> Result<()> {
        self.conn.lock().unwrap().execute(
            "INSERT INTO users (id, email, name, password_hash, role, disabled, created_at) VALUES (?1, ?2, ?3, ?4, ?5, 0, ?6)",
            rusqlite::params![u.id, u.email, u.name, password_hash, u.role, u.created_at],
        )?;
        Ok(())
    }

    pub fn list_users(&self) -> Result<Vec<crate::auth::User>> {
        let c = self.conn.lock().unwrap();
        let mut st = c.prepare("SELECT id, email, name, role, disabled, created_at, last_login_at FROM users ORDER BY created_at")?;
        let rows = st.query_map([], Self::user_row)?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    pub fn get_user(&self, id: &str) -> Result<Option<crate::auth::User>> {
        let c = self.conn.lock().unwrap();
        let mut st = c.prepare("SELECT id, email, name, role, disabled, created_at, last_login_at FROM users WHERE id = ?1")?;
        let mut rows = st.query_map([id], Self::user_row)?;
        Ok(rows.next().transpose()?)
    }

    /// (user, password hash) for a login attempt.
    pub fn user_for_login(&self, email: &str) -> Result<Option<(crate::auth::User, String)>> {
        let c = self.conn.lock().unwrap();
        let mut st = c.prepare("SELECT id, email, name, role, disabled, created_at, last_login_at, password_hash FROM users WHERE email = ?1")?;
        let mut rows = st.query_map([email], |r| Ok((Self::user_row(r)?, r.get::<_, String>(7)?)))?;
        Ok(rows.next().transpose()?)
    }

    pub fn password_hash(&self, user_id: &str) -> Result<Option<String>> {
        let c = self.conn.lock().unwrap();
        let mut st = c.prepare("SELECT password_hash FROM users WHERE id = ?1")?;
        let mut rows = st.query_map([user_id], |r| r.get::<_, String>(0))?;
        Ok(rows.next().transpose()?)
    }

    pub fn update_user(&self, id: &str, name: &str, role: &str, disabled: bool) -> Result<()> {
        self.conn.lock().unwrap().execute(
            "UPDATE users SET name = ?2, role = ?3, disabled = ?4 WHERE id = ?1",
            rusqlite::params![id, name, role, disabled as i64],
        )?;
        Ok(())
    }

    pub fn set_password(&self, id: &str, hash: &str) -> Result<()> {
        self.conn.lock().unwrap().execute("UPDATE users SET password_hash = ?2 WHERE id = ?1", [id, hash])?;
        Ok(())
    }

    pub fn delete_user(&self, id: &str) -> Result<()> {
        let c = self.conn.lock().unwrap();
        c.execute("DELETE FROM sessions WHERE user_id = ?1", [id])?;
        c.execute("DELETE FROM users WHERE id = ?1", [id])?;
        Ok(())
    }

    pub fn touch_login(&self, id: &str) -> Result<()> {
        self.conn.lock().unwrap().execute("UPDATE users SET last_login_at = ?2 WHERE id = ?1", [id, &chrono::Utc::now().to_rfc3339()])?;
        Ok(())
    }

    pub fn create_session(&self, token_hash: &str, user_id: &str, expires_at: &str) -> Result<()> {
        let c = self.conn.lock().unwrap();
        c.execute("DELETE FROM sessions WHERE expires_at < ?1", [chrono::Utc::now().to_rfc3339()])?;
        c.execute(
            "INSERT INTO sessions (token_hash, user_id, created_at, expires_at) VALUES (?1, ?2, ?3, ?4)",
            [token_hash, user_id, &chrono::Utc::now().to_rfc3339(), expires_at],
        )?;
        Ok(())
    }

    /// The active (not expired, not disabled) user for a session.
    pub fn session_user(&self, token_hash: &str) -> Result<Option<crate::auth::User>> {
        let c = self.conn.lock().unwrap();
        let mut st = c.prepare(
            "SELECT u.id, u.email, u.name, u.role, u.disabled, u.created_at, u.last_login_at FROM sessions s
             JOIN users u ON u.id = s.user_id WHERE s.token_hash = ?1 AND s.expires_at > ?2 AND u.disabled = 0",
        )?;
        let mut rows = st.query_map([token_hash, &chrono::Utc::now().to_rfc3339()], Self::user_row)?;
        Ok(rows.next().transpose()?)
    }

    pub fn delete_session(&self, token_hash: &str) -> Result<()> {
        self.conn.lock().unwrap().execute("DELETE FROM sessions WHERE token_hash = ?1", [token_hash])?;
        Ok(())
    }

    pub fn delete_user_sessions(&self, user_id: &str, except: Option<&str>) -> Result<()> {
        self.conn.lock().unwrap().execute(
            "DELETE FROM sessions WHERE user_id = ?1 AND token_hash != ?2",
            [user_id, except.unwrap_or("")],
        )?;
        Ok(())
    }

    // ---------- audit log (written by the Pro edition)

    pub fn audit_insert(&self, user_id: Option<&str>, user_email: Option<&str>, action: &str, target: Option<&str>, detail: Option<&str>, ip: Option<&str>) -> Result<()> {
        self.conn.lock().unwrap().execute(
            "INSERT INTO audit (at, user_id, user_email, action, target, detail, ip) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            rusqlite::params![chrono::Utc::now().to_rfc3339(), user_id, user_email, action, target, detail, ip],
        )?;
        Ok(())
    }

    pub fn audit_list(&self, limit: i64, before: Option<i64>) -> Result<Vec<serde_json::Value>> {
        let c = self.conn.lock().unwrap();
        let mut st = c.prepare(
            "SELECT id, at, user_email, action, target, detail, ip FROM audit WHERE id < ?1 ORDER BY id DESC LIMIT ?2",
        )?;
        let rows = st.query_map(rusqlite::params![before.unwrap_or(i64::MAX), limit], |r| {
            Ok(serde_json::json!({
                "id": r.get::<_, i64>(0)?, "at": r.get::<_, String>(1)?, "user": r.get::<_, Option<String>>(2)?,
                "action": r.get::<_, String>(3)?, "target": r.get::<_, Option<String>>(4)?,
                "detail": r.get::<_, Option<String>>(5)?, "ip": r.get::<_, Option<String>>(6)?,
            }))
        })?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    pub fn get_setting(&self, key: &str) -> Result<Option<String>> {
        let c = self.conn.lock().unwrap();
        let mut st = c.prepare("SELECT value FROM settings WHERE key = ?1")?;
        let mut rows = st.query([key])?;
        Ok(match rows.next()? { Some(r) => Some(r.get(0)?), None => None })
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        self.conn.lock().unwrap().execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            [key, value],
        )?;
        Ok(())
    }

    pub fn delete_setting(&self, key: &str) -> Result<()> {
        self.conn.lock().unwrap().execute("DELETE FROM settings WHERE key = ?1", [key])?;
        Ok(())
    }

    pub fn stats(&self) -> Result<serde_json::Value> {
        let c = self.conn.lock().unwrap();
        let wf: i64 = c.query_row("SELECT COUNT(*) FROM workflows", [], |r| r.get(0))?;
        let active: i64 = c.query_row("SELECT COUNT(*) FROM workflows WHERE active=1", [], |r| r.get(0))?;
        let ex: i64 = c.query_row("SELECT COUNT(*) FROM executions", [], |r| r.get(0))?;
        let failed: i64 = c.query_row("SELECT COUNT(*) FROM executions WHERE status='error'", [], |r| r.get(0))?;
        Ok(serde_json::json!({ "workflows": wf, "active": active, "executions": ex, "failed": failed }))
    }
}
