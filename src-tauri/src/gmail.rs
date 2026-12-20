use crate::classifier;
use crate::models::{JobApplication, SyncResult};
use crate::storage::Storage;
use chrono::Utc;
use mailparse::{parse_mail, MailHeaderMap};
use regex::Regex;
use std::time::Duration;

/// Connects to Gmail via IMAP over TLS using the user's app password.
/// Fetches recent unseen/unprocessed emails, extracts links, fetches publicly accessible
/// link content (with strict timeouts & size caps), and runs the fast decision engine.
pub async fn sync_gmail(
    storage: &Storage,
    use_decision_mode: bool,
) -> Result<SyncResult, String> {
    let settings = storage.load_settings();
    let email = settings.gmail_address.trim().to_string();
    let app_password = storage
        .load_app_password()
        .ok_or_else(|| "Gmail App Password is not configured in Settings.".to_string())?;

    if email.is_empty() {
        return Err("Gmail address is not configured in Settings.".to_string());
    }

    let profile = storage.load_profile();
    let now_str = Utc::now().to_rfc3339();

    let fetched = fetch_raw_messages(&email, &app_password, 50)?;
    let http_client = reqwest::Client::builder()
        .timeout(Duration::from_secs(4))
        .user_agent("JobTrace-LocalReader/0.1")
        .build()
        .map_err(|e| e.to_string())?;

    let mut scanned = 0usize;
    let mut job_found = 0usize;
    let mut upserted = 0usize;

    for (uid, raw_bytes) in fetched {
        if storage.is_email_processed(&uid) {
            continue;
        }
        scanned += 1;

        let parsed = match parse_mail(&raw_bytes) {
            Ok(m) => m,
            Err(_) => {
                let _ = storage.mark_email_processed(&uid, &now_str);
                continue;
            }
        };

        let subject = parsed
            .headers
            .get_first_value("Subject")
            .unwrap_or_else(|| "(No subject)".to_string());
        let sender = parsed
            .headers
            .get_first_value("From")
            .unwrap_or_default();
        let body = extract_body_text(&parsed);

        // Extract up to 2 publicly accessible URLs and read their plain text content
        let urls = extract_urls(&body);
        let mut link_content = String::new();
        for url in urls.into_iter().take(2) {
            if let Some(text) = fetch_public_link_text(&http_client, &url).await {
                link_content.push_str(&text);
                link_content.push('\n');
            }
        }

        let decision = classifier::analyze_email(
            &subject,
            &sender,
            &body,
            &link_content,
            profile.as_ref(),
            use_decision_mode,
        );

        if decision.is_job_related {
            job_found += 1;
            let snippet = body.chars().take(280).collect::<String>();
            let link_summary = if link_content.trim().is_empty() {
                None
            } else {
                Some(link_content.chars().take(240).collect::<String>())
            };

            let app = JobApplication {
                id: None,
                company: decision.company,
                role: decision.role,
                stage: decision.stage,
                match_score: decision.match_score,
                matched_skills: decision.matched_skills,
                missing_skills: decision.missing_skills,
                rejection_reason_hint: decision.rejection_reason_hint,
                source_subject: subject,
                source_sender: sender,
                source_snippet: snippet,
                link_context_summary: link_summary,
                last_updated: now_str.clone(),
                email_uid: uid.clone(),
            };

            if storage.upsert_application(&app).is_ok() {
                upserted += 1;
            }
        }

        let _ = storage.mark_email_processed(&uid, &now_str);
    }

    let mut updated_settings = settings;
    updated_settings.last_sync_at = Some(now_str.clone());
    updated_settings.last_sync_status = format!(
        "Scanned {} new email(s); found {} job update(s).",
        scanned, job_found
    );
    let _ = storage.save_settings(&updated_settings);

    Ok(SyncResult {
        scanned_emails: scanned,
        job_emails_found: job_found,
        updated_or_added: upserted,
        status_message: updated_settings.last_sync_status,
        synced_at: now_str,
    })
}

fn fetch_raw_messages(
    email: &str,
    app_password: &str,
    limit: usize,
) -> Result<Vec<(String, Vec<u8>)>, String> {
    let tls = native_tls::TlsConnector::builder()
        .build()
        .map_err(|e| format!("TLS error: {}", e))?;

    let client = imap::connect(("imap.gmail.com", 993), "imap.gmail.com", &tls)
        .map_err(|e| format!("Could not connect to Gmail IMAP: {}", e))?;

    let mut session = client
        .login(email, app_password)
        .map_err(|(e, _)| format!("Gmail login failed (check app password): {}", e))?;

    session
        .select("INBOX")
        .map_err(|e| format!("Failed to open INBOX: {}", e))?;

    let uids = session
        .uid_search("ALL")
        .map_err(|e| format!("IMAP search failed: {}", e))?;

    let mut sorted_uids: Vec<u32> = uids.into_iter().collect();
    sorted_uids.sort_unstable();
    let recent: Vec<u32> = sorted_uids.into_iter().rev().take(limit).collect();

    let mut out = Vec::new();
    for uid in recent {
        if let Ok(messages) = session.uid_fetch(uid.to_string(), "RFC822") {
            if let Some(msg) = messages.iter().next() {
                if let Some(body) = msg.body() {
                    out.push((uid.to_string(), body.to_vec()));
                }
            }
        }
    }

    let _ = session.logout();
    Ok(out)
}

fn extract_body_text(mail: &mailparse::ParsedMail<'_>) -> String {
    if mail.subparts.is_empty() {
        return mail.get_body().unwrap_or_default();
    }
    let mut text = String::new();
    for part in &mail.subparts {
        let mime = part.ctype.mimetype.to_lowercase();
        if mime == "text/plain" {
            if let Ok(b) = part.get_body() {
                text.push_str(&b);
                text.push('\n');
            }
        } else if !part.subparts.is_empty() {
            text.push_str(&extract_body_text(part));
        }
    }
    text
}

fn extract_urls(text: &str) -> Vec<String> {
    let re = Regex::new(r#"https?://[^\s<>"')\]]+"#).ok();
    let Some(re) = re else { return vec![] };
    re.find_iter(text)
        .map(|m| m.as_str().to_string())
        .filter(|u| {
            let l = u.to_lowercase();
            !l.contains("unsubscribe") && !l.contains("mailto:") && !l.ends_with(".png")
        })
        .collect()
}

async fn fetch_public_link_text(client: &reqwest::Client, url: &str) -> Option<String> {
    let resp = client.get(url).send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let text = resp.text().await.ok()?;
    // Strip basic HTML tags cheaply
    let re_tags = Regex::new(r"<[^>]+>").ok()?;
    let stripped = re_tags.replace_all(&text, " ");
    let compact: String = stripped
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(1500)
        .collect();
    if compact.is_empty() {
        None
    } else {
        Some(compact)
    }
}
