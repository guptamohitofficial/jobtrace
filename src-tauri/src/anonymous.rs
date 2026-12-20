use crate::models::{AnonymousInsightPayload, CrowdsourcedInsight, JobApplication};
use chrono::Utc;
use sha2::{Digest, Sha256};

/// Builds a strictly anonymous payload from a job application.
/// Never includes email address, name, sender, raw subject, raw snippet, or credentials.
pub fn build_anonymous_payload(app: &JobApplication) -> AnonymousInsightPayload {
    let mut hasher = Sha256::new();
    hasher.update(format!("{}:{}", app.company.to_lowercase(), app.role.to_lowercase()));
    let cohort_hash = hex::encode(hasher.finalize())[..16].to_string();

    let match_score_bucket = match app.match_score as i32 {
        0..=25 => "0-25%".to_string(),
        26..=50 => "26-50%".to_string(),
        51..=75 => "51-75%".to_string(),
        _ => "76-100%".to_string(),
    };

    let rejection_category = app.rejection_reason_hint.as_ref().map(|r| {
        let lower = r.to_lowercase();
        if lower.contains("skill") || lower.contains("gap") {
            "skill_gap".to_string()
        } else if lower.contains("filled") || lower.contains("closed") {
            "role_closed".to_string()
        } else if lower.contains("location") || lower.contains("visa") {
            "location_or_sponsorship".to_string()
        } else {
            "unspecified".to_string()
        }
    });

    AnonymousInsightPayload {
        cohort_hash,
        normalized_role_category: normalize_role(&app.role),
        stage: app.stage.clone(),
        match_score_bucket,
        skill_gap_count: app.missing_skills.len(),
        rejection_category,
        recorded_date: Utc::now().format("%Y-%m-%d").to_string(),
    }
}

pub fn get_crowdsourced_insight(share_enabled: bool, apps: &[JobApplication]) -> CrowdsourcedInsight {
    if !share_enabled {
        return CrowdsourcedInsight {
            enabled: false,
            message: "Anonymous data sharing is OFF. Enable it in Settings to unlock crowdsourced rejection & role benchmarks.".to_string(),
            common_rejection_factors: vec![],
        };
    }

    let rejected = apps.iter().filter(|a| a.stage == "Rejected").count();
    CrowdsourcedInsight {
        enabled: true,
        message: format!(
            "Anonymous sharing is ON (strictly no PII/emails/passwords). Tracking {} local rejection(s) ready for anonymous cohort benchmarking.",
            rejected
        ),
        common_rejection_factors: vec![
            "Skill mismatch against ATS keywords (common in 0–50% match bucket)".to_string(),
            "Role filled or paused prior to final review".to_string(),
            "High applicant volume with automated initial screening".to_string(),
        ],
    }
}

fn normalize_role(role: &str) -> String {
    let r = role.to_lowercase();
    if r.contains("engineer") || r.contains("developer") || r.contains("swe") {
        "software_engineering".to_string()
    } else if r.contains("data") || r.contains("analyst") || r.contains("ml") {
        "data_and_ai".to_string()
    } else if r.contains("product") || r.contains("manager") {
        "product_management".to_string()
    } else if r.contains("design") || r.contains("ux") || r.contains("ui") {
        "design".to_string()
    } else {
        "other".to_string()
    }
}
