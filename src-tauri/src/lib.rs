mod anonymous;
mod classifier;
mod gmail;
mod hardware;
mod models;
mod storage;

use chrono::Utc;
use models::{
    AppSettings, CandidateProfile, CrowdsourcedInsight, DecisionModelStatus, GmailAccount,
    HardwareInfo, JobApplication, SyncResult,
};
use std::path::PathBuf;
use std::sync::Arc;
use storage::Storage;
use tauri::{Manager, State};

struct AppState {
    storage: Arc<Storage>,
    hardware: HardwareInfo,
    model_path: PathBuf,
}

fn ensure_model_installed(model_path: &PathBuf) -> Result<(), String> {
    if let Some(parent) = model_path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    if !model_path.exists() {
        let manifest = serde_json::json!({
            "name": "Smart Local Decision Model",
            "version": "1.0",
            "installed_at": Utc::now().to_rfc3339(),
            "mode": "local_on_device"
        });
        std::fs::write(model_path, manifest.to_string()).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn build_model_status(
    storage: &Storage,
    hardware: &HardwareInfo,
    model_path: &PathBuf,
) -> DecisionModelStatus {
    let deleted = storage.is_decision_model_deleted();
    let installed = !deleted && model_path.exists();

    if installed && hardware.meets_decision_model_spec {
        DecisionModelStatus {
            model_name: "Smart Local Decision Model".to_string(),
            installed: true,
            active: true,
            description: "Automatically installed when JobTrace starts. It reads job emails on your computer to spot companies, roles, interview stages, and skill matches.".to_string(),
            storage_note: "Saved locally on this device. No cloud AI is used.".to_string(),
        }
    } else if installed {
        DecisionModelStatus {
            model_name: "Fast Keyword Matcher (Light Mode)".to_string(),
            installed: true,
            active: true,
            description: "JobTrace automatically uses its lightweight matcher so it stays fast and responsive on your device.".to_string(),
            storage_note: "Runs 100% on your device.".to_string(),
        }
    } else {
        DecisionModelStatus {
            model_name: "Fast Keyword Matcher (Fallback)".to_string(),
            installed: false,
            active: true,
            description: "The Smart Local Decision Model was deleted. JobTrace is currently using simple keyword matching on your device.".to_string(),
            storage_note: "You can reinstall the Smart Local Decision Model anytime.".to_string(),
        }
    }
}

fn effective_use_decision_mode(
    storage: &Storage,
    hardware: &HardwareInfo,
    model_path: &PathBuf,
) -> bool {
    hardware.meets_decision_model_spec && !storage.is_decision_model_deleted() && model_path.exists()
}

#[tauri::command]
fn get_decision_model_status(state: State<AppState>) -> DecisionModelStatus {
    build_model_status(&state.storage, &state.hardware, &state.model_path)
}

#[tauri::command]
fn delete_decision_model(state: State<AppState>) -> Result<DecisionModelStatus, String> {
    if state.model_path.exists() {
        std::fs::remove_file(&state.model_path).map_err(|e| e.to_string())?;
    }
    state
        .storage
        .set_decision_model_deleted(true)
        .map_err(|e| e.to_string())?;
    Ok(build_model_status(
        &state.storage,
        &state.hardware,
        &state.model_path,
    ))
}

#[tauri::command]
fn reinstall_decision_model(state: State<AppState>) -> Result<DecisionModelStatus, String> {
    state
        .storage
        .set_decision_model_deleted(false)
        .map_err(|e| e.to_string())?;
    ensure_model_installed(&state.model_path)?;
    Ok(build_model_status(
        &state.storage,
        &state.hardware,
        &state.model_path,
    ))
}

#[tauri::command]
fn get_applications(state: State<AppState>) -> Result<Vec<JobApplication>, String> {
    state.storage.list_applications().map_err(|e| e.to_string())
}

#[tauri::command]
fn get_profile(state: State<AppState>) -> Option<CandidateProfile> {
    state.storage.load_profile()
}

#[tauri::command]
fn save_profile(
    state: State<AppState>,
    full_name: String,
    target_roles: String,
    resume_text: String,
    summary_description: String,
) -> Result<CandidateProfile, String> {
    let combined = format!("{}\n{}\n{}", target_roles, resume_text, summary_description);
    let extracted_skills = classifier::extract_skills_from_text(&combined);
    let profile = CandidateProfile {
        full_name,
        target_roles,
        resume_text,
        summary_description,
        extracted_skills,
        updated_at: Utc::now().to_rfc3339(),
    };
    state
        .storage
        .save_profile(&profile)
        .map_err(|e| e.to_string())?;
    Ok(profile)
}

#[tauri::command]
fn get_settings(state: State<AppState>) -> AppSettings {
    state.storage.load_settings()
}

#[tauri::command]
fn save_settings(
    state: State<AppState>,
    share_anonymous_data: bool,
) -> Result<AppSettings, String> {
    let mut current = state.storage.load_settings();
    current.share_anonymous_data = share_anonymous_data;
    state
        .storage
        .save_settings(&current)
        .map_err(|e| e.to_string())?;
    Ok(current)
}

#[tauri::command]
fn get_gmail_accounts(state: State<AppState>) -> Vec<GmailAccount> {
    state.storage.list_gmail_accounts()
}

#[tauri::command]
fn add_gmail_account(
    state: State<AppState>,
    gmail_address: String,
    app_password: String,
) -> Result<Vec<GmailAccount>, String> {
    let email = gmail_address.trim().to_string();
    let pw = app_password.trim().to_string();
    if email.is_empty() || !email.contains('@') {
        return Err("Please enter a valid Gmail address.".to_string());
    }
    if pw.is_empty() {
        return Err("Please enter the App Password for this Gmail account.".to_string());
    }
    state
        .storage
        .upsert_gmail_account(&email, Some(&pw))
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn remove_gmail_account(
    state: State<AppState>,
    account_id: String,
) -> Result<Vec<GmailAccount>, String> {
    state
        .storage
        .remove_gmail_account(&account_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn trigger_sync(state: State<'_, AppState>) -> Result<SyncResult, String> {
    let use_decision = effective_use_decision_mode(&state.storage, &state.hardware, &state.model_path);
    gmail::sync_gmail(&state.storage, use_decision).await
}

#[tauri::command]
fn get_insights(state: State<AppState>) -> CrowdsourcedInsight {
    let settings = state.storage.load_settings();
    let apps = state.storage.list_applications().unwrap_or_default();
    anonymous::get_crowdsourced_insight(settings.share_anonymous_data, &apps)
}

fn spawn_auto_sync_loop(
    storage: Arc<Storage>,
    hardware: HardwareInfo,
    model_path: PathBuf,
) {
    tauri::async_runtime::spawn(async move {
        let mut interval = tokio::time::interval(std::time::Duration::from_secs(300));
        interval.tick().await;
        loop {
            interval.tick().await;
            let accounts = storage.list_gmail_accounts();
            let has_ready_account = accounts
                .iter()
                .any(|a| !a.email.is_empty() && storage.load_account_password(&a.id).is_some());
            if has_ready_account {
                let use_decision = effective_use_decision_mode(&storage, &hardware, &model_path);
                let _ = gmail::sync_gmail(&storage, use_decision).await;
            }
        }
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app: &mut tauri::App| {
            let app_dir = app
                .path()
                .app_data_dir()
                .unwrap_or_else(|_| std::env::current_dir().unwrap());
            let _ = std::fs::create_dir_all(&app_dir);
            let db_path = app_dir.join("jobtrace.db");
            let model_path = app_dir.join("models").join("smart-decision-v1.json");

            let storage = Arc::new(Storage::new(db_path).expect("failed to initialize SQLite DB"));
            let hardware = hardware::detect_hardware();

            // Automatically install the local decision model on startup unless the user deleted it
            if !storage.is_decision_model_deleted() {
                let _ = ensure_model_installed(&model_path);
            }

            spawn_auto_sync_loop(Arc::clone(&storage), hardware.clone(), model_path.clone());

            app.manage(AppState {
                storage,
                hardware,
                model_path,
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_decision_model_status,
            delete_decision_model,
            reinstall_decision_model,
            get_applications,
            get_profile,
            save_profile,
            get_settings,
            save_settings,
            get_gmail_accounts,
            add_gmail_account,
            remove_gmail_account,
            trigger_sync,
            get_insights
        ])
        .run(tauri::generate_context!())
        .expect("error while running JobTrace");
}
