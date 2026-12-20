mod anonymous;
mod classifier;
mod gmail;
mod hardware;
mod models;
mod storage;

use chrono::Utc;
use models::{
    AppSettings, CandidateProfile, CrowdsourcedInsight, HardwareInfo, JobApplication, SyncResult,
};
use std::sync::Arc;
use storage::Storage;
use tauri::{AppHandle, Manager, State};

struct AppState {
    storage: Arc<Storage>,
    hardware: HardwareInfo,
}

#[tauri::command]
fn get_hardware_info(state: State<AppState>) -> HardwareInfo {
    state.hardware.clone()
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
    let mut s = state.storage.load_settings();
    s.has_app_password = state.storage.load_app_password().is_some();
    s
}

#[tauri::command]
fn save_settings(
    state: State<AppState>,
    gmail_address: String,
    app_password: Option<String>,
    share_anonymous_data: bool,
) -> Result<AppSettings, String> {
    if let Some(pw) = app_password {
        if !pw.trim().is_empty() {
            state
                .storage
                .save_app_password(pw.trim())
                .map_err(|e| e.to_string())?;
        }
    }
    let mut current = state.storage.load_settings();
    current.gmail_address = gmail_address.trim().to_string();
    current.share_anonymous_data = share_anonymous_data;
    current.has_app_password = state.storage.load_app_password().is_some();
    state
        .storage
        .save_settings(&current)
        .map_err(|e| e.to_string())?;
    Ok(current)
}

#[tauri::command]
async fn trigger_sync(state: State<'_, AppState>) -> Result<SyncResult, String> {
    gmail::sync_gmail(&state.storage, state.hardware.meets_decision_model_spec).await
}

#[tauri::command]
fn get_insights(state: State<AppState>) -> CrowdsourcedInsight {
    let settings = state.storage.load_settings();
    let apps = state.storage.list_applications().unwrap_or_default();
    anonymous::get_crowdsourced_insight(settings.share_anonymous_data, &apps)
}

fn spawn_auto_sync_loop(storage: Arc<Storage>, use_decision_mode: bool) {
    tauri::async_runtime::spawn(async move {
        let mut interval = tokio::time::interval(std::time::Duration::from_secs(300));
        // Skip immediate tick on startup so the user controls first sync or waits 5 min
        interval.tick().await;
        loop {
            interval.tick().await;
            let settings = storage.load_settings();
            if !settings.gmail_address.is_empty() && storage.load_app_password().is_some() {
                let _ = gmail::sync_gmail(&storage, use_decision_mode).await;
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

            let storage = Arc::new(Storage::new(db_path).expect("failed to initialize SQLite DB"));
            let hardware = hardware::detect_hardware();

            spawn_auto_sync_loop(Arc::clone(&storage), hardware.meets_decision_model_spec);

            app.manage(AppState { storage, hardware });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_hardware_info,
            get_applications,
            get_profile,
            save_profile,
            get_settings,
            save_settings,
            trigger_sync,
            get_insights
        ])
        .run(tauri::generate_context!())
        .expect("error while running JobTrace");
}
