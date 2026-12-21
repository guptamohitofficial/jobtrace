use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HardwareInfo {
    pub total_ram_gb: f64,
    pub cpu_brand: String,
    pub cpu_cores: usize,
    pub meets_decision_model_spec: bool,
    pub recommended_mode: String, // "decision_model" or "keyword_fallback"
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CandidateProfile {
    pub full_name: String,
    pub target_roles: String,
    pub resume_text: String,
    pub summary_description: String,
    pub extracted_skills: Vec<String>,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GmailAccount {
    pub id: String,
    pub email: String,
    pub has_app_password: bool,
    pub last_sync_at: Option<String>,
    pub last_sync_status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DecisionModelStatus {
    pub model_name: String,
    pub installed: bool,
    pub active: bool,
    pub description: String,
    pub storage_note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    #[serde(default)]
    pub gmail_address: String,
    #[serde(default)]
    pub has_app_password: bool,
    #[serde(default = "default_auto_sync")]
    pub auto_sync_minutes: u64,
    #[serde(default = "default_share_anonymous")]
    pub share_anonymous_data: bool,
    #[serde(default)]
    pub last_sync_at: Option<String>,
    #[serde(default)]
    pub last_sync_status: String,
}

fn default_auto_sync() -> u64 {
    5
}

fn default_share_anonymous() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobApplication {
    pub id: Option<i64>,
    pub company: String,
    pub role: String,
    pub stage: String, // Applied | Assessment | Interview | Offer | Rejected | FollowUp
    pub match_score: f64,
    pub matched_skills: Vec<String>,
    pub missing_skills: Vec<String>,
    pub rejection_reason_hint: Option<String>,
    pub source_subject: String,
    pub source_sender: String,
    pub source_snippet: String,
    pub link_context_summary: Option<String>,
    pub last_updated: String,
    pub email_uid: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncResult {
    pub scanned_emails: usize,
    pub job_emails_found: usize,
    pub updated_or_added: usize,
    pub status_message: String,
    pub synced_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DecisionOutput {
    pub is_job_related: bool,
    pub confidence: f64,
    pub company: String,
    pub role: String,
    pub stage: String,
    pub rejection_reason_hint: Option<String>,
    pub match_score: f64,
    pub matched_skills: Vec<String>,
    pub missing_skills: Vec<String>,
    pub engine_used: String,
}

/// Strictly anonymous payload used ONLY when the user opts into sharing.
/// Contains zero PII, zero email addresses, zero raw email text, and zero credentials.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnonymousInsightPayload {
    pub cohort_hash: String,
    pub normalized_role_category: String,
    pub stage: String,
    pub match_score_bucket: String,
    pub skill_gap_count: usize,
    pub rejection_category: Option<String>,
    pub recorded_date: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CrowdsourcedInsight {
    pub enabled: bool,
    pub message: String,
    pub common_rejection_factors: Vec<String>,
}
