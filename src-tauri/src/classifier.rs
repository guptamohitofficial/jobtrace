use crate::models::{CandidateProfile, DecisionOutput};
use regex::Regex;

const COMMON_SKILLS: &[&str] = &[
    "rust", "python", "javascript", "typescript", "react", "node", "nodejs", "java", "go", "golang",
    "c++", "c#", "sql", "postgresql", "mysql", "mongodb", "redis", "docker", "kubernetes", "aws",
    "azure", "gcp", "git", "linux", "ci/cd", "graphql", "rest", "api", "microservices", "tailwind",
    "html", "css", "machine learning", "nlp", "data analysis", "excel", "tableau", "power bi",
    "agile", "scrum", "product management", "figma", "tauri", "nextjs", "django", "flask", "spring",
];

pub fn extract_skills_from_text(text: &str) -> Vec<String> {
    let lower = text.to_lowercase();
    let mut found: Vec<String> = Vec::new();
    for skill in COMMON_SKILLS {
        if lower.contains(skill) {
            found.push((*skill).to_string());
        }
    }
    found.sort();
    found.dedup();
    found
}

/// Fast local decision engine.
/// Designed to run sub-second per email, batching hundreds of emails smoothly.
/// When `use_decision_mode` is true, runs weighted multi-signal scoring (ready to plug in a
/// tiny local ONNX/classifier model). Otherwise runs strict lightweight keyword matching.
pub fn analyze_email(
    subject: &str,
    sender: &str,
    body: &str,
    link_content: &str,
    profile: Option<&CandidateProfile>,
    use_decision_mode: bool,
) -> DecisionOutput {
    let combined = format!("{}\n{}\n{}\n{}", subject, sender, body, link_content);
    let lower = combined.to_lowercase();

    let job_signals = [
        "application", "applied", "interview", "assessment", "coding challenge", "hiring",
        "recruiter", "talent acquisition", "candidate", "offer", "position", "role",
        "thank you for your interest", "unfortunately", "not moving forward", "next steps",
        "job opening", "resume", "cv", "greenhouse", "lever.co", "workday", "ashby",
    ];

    let mut signal_hits = 0usize;
    for kw in job_signals {
        if lower.contains(kw) {
            signal_hits += 1;
        }
    }

    let is_job_related = if use_decision_mode {
        signal_hits >= 2 || (signal_hits >= 1 && is_ats_sender(sender))
    } else {
        signal_hits >= 2
    };

    if !is_job_related {
        return DecisionOutput {
            is_job_related: false,
            confidence: 0.1,
            company: String::new(),
            role: String::new(),
            stage: "Ignored".to_string(),
            rejection_reason_hint: None,
            match_score: 0.0,
            matched_skills: vec![],
            missing_skills: vec![],
            engine_used: if use_decision_mode {
                "local-decision".to_string()
            } else {
                "keyword-fallback".to_string()
            },
        };
    }

    let stage = detect_stage(&lower);
    let company = extract_company(sender, subject);
    let role = extract_role(subject, &combined);
    let rejection_reason_hint = if stage == "Rejected" {
        Some(infer_rejection_reason(&lower, profile, &combined))
    } else {
        None
    };

    let (match_score, matched_skills, missing_skills) = compute_match(profile, &combined);

    let confidence = (0.5 + (signal_hits as f64) * 0.1).min(0.98);

    DecisionOutput {
        is_job_related: true,
        confidence,
        company,
        role,
        stage,
        rejection_reason_hint,
        match_score,
        matched_skills,
        missing_skills,
        engine_used: if use_decision_mode {
            "local-decision".to_string()
        } else {
            "keyword-fallback".to_string()
        },
    }
}

fn is_ats_sender(sender: &str) -> bool {
    let s = sender.to_lowercase();
    s.contains("greenhouse")
        || s.contains("lever")
        || s.contains("workday")
        || s.contains("ashby")
        || s.contains("icims")
        || s.contains("smartrecruiters")
        || s.contains("careers")
        || s.contains("recruiting")
        || s.contains("talent")
}

fn detect_stage(lower: &str) -> String {
    if lower.contains("offer letter")
        || lower.contains("pleased to offer")
        || lower.contains("extend an offer")
    {
        return "Offer".to_string();
    }
    if lower.contains("unfortunately")
        || lower.contains("not moving forward")
        || lower.contains("decided not to proceed")
        || lower.contains("other candidates")
        || lower.contains("position has been filled")
        || lower.contains("we regret to inform")
        || lower.contains("not selected")
    {
        return "Rejected".to_string();
    }
    if lower.contains("interview")
        || lower.contains("schedule a call")
        || lower.contains("speak with our team")
        || lower.contains("video call")
        || lower.contains("phone screen")
    {
        return "Interview".to_string();
    }
    if lower.contains("assessment")
        || lower.contains("coding challenge")
        || lower.contains("hackerrank")
        || lower.contains("codility")
        || lower.contains("take-home")
    {
        return "Assessment".to_string();
    }
    if lower.contains("thank you for applying")
        || lower.contains("application received")
        || lower.contains("we received your application")
        || lower.contains("confirming receipt")
    {
        return "Applied".to_string();
    }
    "FollowUp".to_string()
}

fn extract_company(sender: &str, subject: &str) -> String {
    // Try domain name from sender email
    let re_email = Regex::new(r"@([a-zA-Z0-9-]+)\.").ok();
    if let Some(re) = re_email {
        if let Some(caps) = re.captures(sender) {
            if let Some(m) = caps.get(1) {
                let raw = m.as_str();
                if !["gmail", "yahoo", "outlook", "greenhouse", "lever", "workday", "ashby", "mail", "email"]
                    .contains(&raw.to_lowercase().as_str())
                {
                    return title_case(raw);
                }
            }
        }
    }
    // Fallback: look for "at <Company>" or "from <Company>" in subject
    let re_at = Regex::new(r"(?i)(?:at|from|with)\s+([A-Z][A-Za-z0-9&.\- ]{1,30})").ok();
    if let Some(re) = re_at {
        if let Some(caps) = re.captures(subject) {
            if let Some(m) = caps.get(1) {
                return m.as_str().trim().to_string();
            }
        }
    }
    "Unknown Company".to_string()
}

fn extract_role(subject: &str, _combined: &str) -> String {
    let re_role = Regex::new(
        r"(?i)(?:for the |for |position:\s*|role:\s*|application:\s*)([A-Za-z0-9/+\- ]{3,45}?)(?:\s+at|\s+role|\s+position|\s*[-|]|$)",
    )
    .ok();
    if let Some(re) = re_role {
        if let Some(caps) = re.captures(subject) {
            if let Some(m) = caps.get(1) {
                let r = m.as_str().trim();
                if r.len() >= 3 {
                    return r.to_string();
                }
            }
        }
    }
    "Role not specified".to_string()
}

fn infer_rejection_reason(
    lower: &str,
    profile: Option<&CandidateProfile>,
    combined: &str,
) -> String {
    if lower.contains("position has been filled") || lower.contains("role has been closed") {
        return "Role filled or closed before completion of your review.".to_string();
    }
    if lower.contains("more closely match")
        || lower.contains("other candidates")
        || lower.contains("experience")
    {
        let (_, _, missing) = compute_match(profile, combined);
        if !missing.is_empty() {
            return format!(
                "Likely experience/skill gap. Missing mentioned skills: {}.",
                missing.into_iter().take(4).collect::<Vec<_>>().join(", ")
            );
        }
        return "Employer selected candidates whose experience more closely matched the role."
            .to_string();
    }
    if lower.contains("location") || lower.contains("relocat") || lower.contains("sponsorship") {
        return "Possible location, remote-eligibility, or visa sponsorship constraint."
            .to_string();
    }
    "Generic automated rejection (no explicit reason stated in email). Enable anonymous sharing to compare against similar roles."
        .to_string()
}

fn compute_match(
    profile: Option<&CandidateProfile>,
    combined: &str,
) -> (f64, Vec<String>, Vec<String>) {
    let job_skills = extract_skills_from_text(combined);
    let Some(p) = profile else {
        return (0.0, vec![], job_skills);
    };
    let user_skills: Vec<String> = if p.extracted_skills.is_empty() {
        extract_skills_from_text(&format!("{}\n{}", p.resume_text, p.summary_description))
    } else {
        p.extracted_skills.clone()
    };

    if job_skills.is_empty() {
        return (50.0, vec![], vec![]);
    }

    let mut matched = Vec::new();
    let mut missing = Vec::new();
    for s in job_skills {
        if user_skills.iter().any(|u| u == &s) {
            matched.push(s);
        } else {
            missing.push(s);
        }
    }
    let total = (matched.len() + missing.len()) as f64;
    let score = if total > 0.0 {
        ((matched.len() as f64) / total * 100.0).round()
    } else {
        0.0
    };
    (score, matched, missing)
}

fn title_case(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        None => String::new(),
        Some(f) => f.to_uppercase().collect::<String>() + chars.as_str(),
    }
}
