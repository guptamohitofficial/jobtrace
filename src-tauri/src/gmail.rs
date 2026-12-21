use crate::classifier;
use crate::models::{JobApplication, SyncResult};
use crate::storage::Storage;
use chrono::Utc;
use mailparse::{parse_mail, MailHeaderMap};
use regex::Regex;
use std::time::Duration;

/// Connects to each configured Gmail account from the user's device,
/// checks recent emails for job updates, and runs the local decision engine.
pub async fn sync_gmail(
    storage: &Storage,
    use_decision_mode: bool,
) -> Result<SyncResult, String> {
    let mut accounts = storage.list_gmail_accounts();
    let configured_count = accounts
        .iter()
        .filter(|a| !a.email.is_empty() && storage.load_account_password(&a.id).is_some())
        .count();

    if configured_count == 0 {
        return Err("No Gmail account is connected yet. Add one in Settings to start syncing.".to_string());
    }

    let profile = storage.load_profile();
    let now_str = Utc::now().to_rfc3339();
    let http_client = reqwest::Client::builder()
        .timeout(Duration::from_secs(4))
        .user_agent("JobTrace-LocalReader/0.1")
        .build()
        .map_err(|e| e.to_string())?;

    let mut total_scanned = 0usize;
    let mut total_job_found = 0usize;
    let mut total_upserted = 0usize;
    let mut errors: Vec<String> = Vec::new();
    let mut synced_accounts = 0usize;

    for acc in accounts.iter_mut() {
        let Some(app_password) = storage.load_account_password(&acc.id) else {
            acc.last_sync_status = "Missing App Password".to_string();
            continue;
        };

        let fetched = match fetch_raw_messages(&acc.email, &app_password, 50) {
            Ok(msgs) => msgs,
            Err(err) => {
                acc.last_sync_status = format!("Could not connect: {}", err);
                errors.push(format!("{}: {}", acc.email, err));
                continue;
            }
        };

        synced_accounts += 1;
        let mut acc_scanned = 0usize;
        let mut acc_job_found = 0usize;

        for (uid, raw_bytes) in fetched {
            let scoped_uid = format!("{}:{}", acc.email.to_lowercase(), uid);
            if storage.is_email_processed(&scoped_uid) {
                continue;
            }
            acc_scanned += 1;
            total_scanned += 1;

            let parsed = match parse_mail(&raw_bytes) {
                Ok(m) => m,
                Err(_) => {
                    let _ = storage.mark_email_processed(&scoped_uid, &now_str);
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
                acc_job_found += 1;
                total_job_found += 1;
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
                    email_uid: scoped_uid.clone(),
                };

                if storage.upsert_application(&app).is_ok() {
                    total_upserted += 1;
                }
            }

            let _ = storage.mark_email_processed(&scoped_uid, &now_str);
        }

        acc.last_sync_at = Some(now_str.clone());
        acc.last_sync_status = format!(
            "Checked {} new email(s) · {} job update(s)",
            acc_scanned, acc_job_found
        );
    }

    let _ = storage.save_gmail_accounts(&accounts);

    if synced_accounts == 0 && !errors.is_empty() {
        return Err(errors.join("; "));
    }

    let mut updated_settings = storage.load_settings();
    updated_settings.last_sync_at = Some(now_str.clone());
    updated_settings.last_sync_status = format!(
        "Checked {} inbox(es) · {} new email(s), {} job update(s)",
        synced_accounts, total_scanned, total_job_found
    );
    let _ = storage.save_settings(&updated_settings);

    Ok(SyncResult {
        scanned_emails: total_scanned,
        job_emails_found: total_job_found,
        updated_or_added: total_upserted,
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
        .map_err(|e| format!("Connection security error: {}", e))?;

    let client = imap::connect(("imap.gmail.com", 993), "imap.gmail.com", &tls)
        .map_err(|e| format!("Could not reach Gmail: {}", e))?;

    let mut session = client
        .login(email, app_password)
        .map_err(|(e, _)| format!("Sign-in failed (please check your App Password): {}", e))?;

    session
        .select("INBOX")
        .map_err(|e| format!("Could not open Inbox: {}", e))?;

    let uids = session
        .uid_search("ALL")
        .map_err(|e| format!("Could not read email list: {}", e))?;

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
