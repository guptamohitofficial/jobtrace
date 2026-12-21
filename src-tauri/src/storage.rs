use crate::models::{AppSettings, CandidateProfile, GmailAccount, JobApplication};
use rusqlite::{params, Connection, Result};
use std::path::PathBuf;

pub struct Storage {
    db_path: PathBuf,
}

impl Storage {
    pub fn new(db_path: PathBuf) -> Result<Self> {
        let storage = Self { db_path };
        storage.init()?;
        Ok(storage)
    }

    fn conn(&self) -> Result<Connection> {
        Connection::open(&self.db_path)
    }

    fn init(&self) -> Result<()> {
        let conn = self.conn()?;
        conn.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS applications (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                company TEXT NOT NULL,
                role TEXT NOT NULL,
                stage TEXT NOT NULL,
                match_score REAL NOT NULL,
                matched_skills TEXT NOT NULL,
                missing_skills TEXT NOT NULL,
                rejection_reason_hint TEXT,
                source_subject TEXT NOT NULL,
                source_sender TEXT NOT NULL,
                source_snippet TEXT NOT NULL,
                link_context_summary TEXT,
                last_updated TEXT NOT NULL,
                email_uid TEXT UNIQUE NOT NULL
            );

            CREATE TABLE IF NOT EXISTS processed_emails (
                uid TEXT PRIMARY KEY,
                processed_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS kv_store (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );
            ",
        )?;
        Ok(())
    }

    pub fn is_email_processed(&self, uid: &str) -> bool {
        let Ok(conn) = self.conn() else { return false };
        let count: i64 = conn
            .query_row(
                "SELECT COUNT(1) FROM processed_emails WHERE uid = ?1",
                params![uid],
                |row| row.get(0),
            )
            .unwrap_or(0);
        count > 0
    }

    pub fn mark_email_processed(&self, uid: &str, timestamp: &str) -> Result<()> {
        let conn = self.conn()?;
        conn.execute(
            "INSERT OR IGNORE INTO processed_emails (uid, processed_at) VALUES (?1, ?2)",
            params![uid, timestamp],
        )?;
        Ok(())
    }

    pub fn upsert_application(&self, app: &JobApplication) -> Result<()> {
        let conn = self.conn()?;
        let matched = serde_json::to_string(&app.matched_skills).unwrap_or_else(|_| "[]".to_string());
        let missing = serde_json::to_string(&app.missing_skills).unwrap_or_else(|_| "[]".to_string());
        conn.execute(
            "
            INSERT INTO applications (
                company, role, stage, match_score, matched_skills, missing_skills,
                rejection_reason_hint, source_subject, source_sender, source_snippet,
                link_context_summary, last_updated, email_uid
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
            ON CONFLICT(email_uid) DO UPDATE SET
                stage = excluded.stage,
                match_score = excluded.match_score,
                rejection_reason_hint = excluded.rejection_reason_hint,
                last_updated = excluded.last_updated
            ",
            params![
                app.company,
                app.role,
                app.stage,
                app.match_score,
                matched,
                missing,
                app.rejection_reason_hint,
                app.source_subject,
                app.source_sender,
                app.source_snippet,
                app.link_context_summary,
                app.last_updated,
                app.email_uid
            ],
        )?;
        Ok(())
    }

    pub fn list_applications(&self) -> Result<Vec<JobApplication>> {
        let conn = self.conn()?;
        let mut stmt = conn.prepare(
            "SELECT id, company, role, stage, match_score, matched_skills, missing_skills,
                    rejection_reason_hint, source_subject, source_sender, source_snippet,
                    link_context_summary, last_updated, email_uid
             FROM applications ORDER BY last_updated DESC",
        )?;
        let rows = stmt.query_map([], |row| {
            let matched_json: String = row.get(5)?;
            let missing_json: String = row.get(6)?;
            Ok(JobApplication {
                id: Some(row.get(0)?),
                company: row.get(1)?,
                role: row.get(2)?,
                stage: row.get(3)?,
                match_score: row.get(4)?,
                matched_skills: serde_json::from_str(&matched_json).unwrap_or_default(),
                missing_skills: serde_json::from_str(&missing_json).unwrap_or_default(),
                rejection_reason_hint: row.get(7)?,
                source_subject: row.get(8)?,
                source_sender: row.get(9)?,
                source_snippet: row.get(10)?,
                link_context_summary: row.get(11)?,
                last_updated: row.get(12)?,
                email_uid: row.get(13)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn save_kv(&self, key: &str, value: &str) -> Result<()> {
        let conn = self.conn()?;
        conn.execute(
            "INSERT INTO kv_store (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    pub fn get_kv(&self, key: &str) -> Option<String> {
        let conn = self.conn().ok()?;
        conn.query_row("SELECT value FROM kv_store WHERE key = ?1", params![key], |row| {
            row.get(0)
        })
        .ok()
    }

    pub fn delete_kv(&self, key: &str) -> Result<()> {
        let conn = self.conn()?;
        conn.execute("DELETE FROM kv_store WHERE key = ?1", params![key])?;
        Ok(())
    }

    pub fn load_profile(&self) -> Option<CandidateProfile> {
        let raw = self.get_kv("candidate_profile")?;
        serde_json::from_str(&raw).ok()
    }

    pub fn save_profile(&self, profile: &CandidateProfile) -> Result<()> {
        let raw = serde_json::to_string(profile).unwrap_or_default();
        self.save_kv("candidate_profile", &raw)
    }

    pub fn load_settings(&self) -> AppSettings {
        let raw = self.get_kv("app_settings");
        raw.and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or(AppSettings {
                gmail_address: String::new(),
                has_app_password: false,
                auto_sync_minutes: 5,
                share_anonymous_data: true,
                last_sync_at: None,
                last_sync_status: "Not synced yet".to_string(),
            })
    }

    pub fn save_settings(&self, settings: &AppSettings) -> Result<()> {
        let raw = serde_json::to_string(settings).unwrap_or_default();
        self.save_kv("app_settings", &raw)
    }

    pub fn save_account_password(&self, account_id: &str, password: &str) -> Result<()> {
        let key = format!("gmail_app_password:{}", account_id);
        self.save_kv(&key, password)
    }

    pub fn load_account_password(&self, account_id: &str) -> Option<String> {
        let key = format!("gmail_app_password:{}", account_id);
        self.get_kv(&key).filter(|s| !s.is_empty())
    }

    pub fn delete_account_password(&self, account_id: &str) -> Result<()> {
        let key = format!("gmail_app_password:{}", account_id);
        self.delete_kv(&key)
    }

    pub fn load_app_password(&self) -> Option<String> {
        self.get_kv("gmail_app_password").filter(|s| !s.is_empty())
    }

    pub fn list_gmail_accounts(&self) -> Vec<GmailAccount> {
        if let Some(raw) = self.get_kv("gmail_accounts") {
            if let Ok(mut accounts) = serde_json::from_str::<Vec<GmailAccount>>(&raw) {
                for acc in &mut accounts {
                    acc.has_app_password = self.load_account_password(&acc.id).is_some();
                }
                return accounts;
            }
        }

        // Seamless migration from single-account legacy storage
        let legacy_settings = self.load_settings();
        let legacy_email = legacy_settings.gmail_address.trim().to_lowercase();
        if !legacy_email.is_empty() {
            let id = legacy_email.clone();
            if let Some(pw) = self.load_app_password() {
                let _ = self.save_account_password(&id, &pw);
            }
            let migrated = vec![GmailAccount {
                id: id.clone(),
                email: legacy_email,
                has_app_password: self.load_account_password(&id).is_some(),
                last_sync_at: legacy_settings.last_sync_at,
                last_sync_status: legacy_settings.last_sync_status,
            }];
            let _ = self.save_gmail_accounts(&migrated);
            return migrated;
        }

        Vec::new()
    }

    pub fn save_gmail_accounts(&self, accounts: &[GmailAccount]) -> Result<()> {
        let raw = serde_json::to_string(accounts).unwrap_or_else(|_| "[]".to_string());
        self.save_kv("gmail_accounts", &raw)
    }

    pub fn upsert_gmail_account(
        &self,
        email: &str,
        app_password: Option<&str>,
    ) -> Result<Vec<GmailAccount>> {
        let clean_email = email.trim().to_lowercase();
        if clean_email.is_empty() {
            return Ok(self.list_gmail_accounts());
        }
        let id = clean_email.clone();

        if let Some(pw) = app_password {
            let trimmed_pw = pw.trim();
            if !trimmed_pw.is_empty() {
                self.save_account_password(&id, trimmed_pw)?;
            }
        }

        let mut accounts = self.list_gmail_accounts();
        let has_pw = self.load_account_password(&id).is_some();
        if let Some(existing) = accounts.iter_mut().find(|a| a.id == id) {
            existing.email = clean_email;
            existing.has_app_password = has_pw;
        } else {
            accounts.push(GmailAccount {
                id,
                email: clean_email,
                has_app_password: has_pw,
                last_sync_at: None,
                last_sync_status: "Ready to sync".to_string(),
            });
        }

        self.save_gmail_accounts(&accounts)?;
        Ok(accounts)
    }

    pub fn remove_gmail_account(&self, account_id: &str) -> Result<Vec<GmailAccount>> {
        let mut accounts = self.list_gmail_accounts();
        accounts.retain(|a| a.id != account_id);
        let _ = self.delete_account_password(account_id);
        self.save_gmail_accounts(&accounts)?;
        Ok(accounts)
    }

    pub fn is_decision_model_deleted(&self) -> bool {
        self.get_kv("decision_model_deleted")
            .map(|v| v == "true")
            .unwrap_or(false)
    }

    pub fn set_decision_model_deleted(&self, deleted: bool) -> Result<()> {
        self.save_kv("decision_model_deleted", if deleted { "true" } else { "false" })
    }
}
