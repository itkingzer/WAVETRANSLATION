#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod capture;
mod ocr;
mod state;
mod translator;

use serde::{Deserialize, Serialize};
use state::{AppStateSnapshot, CharacterProfile, GameProfile, Roi, SharedState, SubtitlePayload};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder};

// GitHub repository สำหรับเช็กอัปเดตและ Releases
const GITHUB_REPO: &str = "itkingzer/WAVETRANSLATION";

#[derive(Debug, Deserialize)]
struct ConfigUpdate {
    provider: String,
    category: String,
    mc_gender: String,
    hide_speaker_on_overlay: bool,
    source_lang: String,
    model_name: String,
    api_key: String,
    local_url: String,
    local_model: String,
    stability_ms: u64,
    game_tone: String,
    glossary: String,
    target_window: String,
    font_size: u32,
    text_color: String,
    outline_color: String,
    outline_width: u8,
    bg_opacity: u8,
    characters: Vec<CharacterProfile>,
    story_summary: String,
}

#[derive(Debug, Clone, serde::Serialize)]
struct OverlayStylePayload {
    font_size: u32,
    text_color: String,
    outline_color: String,
    outline_width: u8,
    bg_opacity: u8,
    characters: Vec<CharacterProfile>,
    hide_speaker_on_overlay: bool,
}

#[tauri::command]
fn get_app_state(state: State<'_, Arc<SharedState>>) -> AppStateSnapshot {
    state.snapshot()
}

#[tauri::command]
fn save_config(app: AppHandle, state: State<'_, Arc<SharedState>>, config: ConfigUpdate) {
    let style_payload = OverlayStylePayload {
        font_size: config.font_size.clamp(16, 60),
        text_color: config.text_color.clone(),
        outline_color: config.outline_color.clone(),
        outline_width: config.outline_width.min(6),
        bg_opacity: config.bg_opacity.min(100),
        characters: config.characters.clone(),
        hide_speaker_on_overlay: config.hide_speaker_on_overlay,
    };
    {
        let mut cfg = state.config.lock().unwrap();
        cfg.provider = config.provider;
        cfg.category = config.category;
        cfg.mc_gender = config.mc_gender;
        cfg.hide_speaker_on_overlay = config.hide_speaker_on_overlay;
        cfg.source_lang = config.source_lang;
        cfg.model_name = config.model_name;
        cfg.api_key = config.api_key;
        cfg.local_url = config.local_url;
        cfg.local_model = config.local_model;
        cfg.stability_ms = config.stability_ms;
        cfg.game_tone = config.game_tone;
        cfg.glossary = config.glossary;
        cfg.target_window = config.target_window;
        cfg.font_size = style_payload.font_size;
        cfg.text_color = style_payload.text_color.clone();
        cfg.outline_color = style_payload.outline_color.clone();
        cfg.outline_width = style_payload.outline_width;
        cfg.bg_opacity = style_payload.bg_opacity;
        cfg.characters = style_payload.characters.clone();
        cfg.story_summary = config.story_summary;
        cfg.sync_active_to_profile();
    }
    state.save_to_disk();
    let _ = app.emit("overlay-style-updated", style_payload);
}

#[tauri::command]
fn switch_game_profile(
    app: AppHandle,
    state: State<'_, Arc<SharedState>>,
    name: String,
) -> AppStateSnapshot {
    let style_payload = {
        let mut cfg = state.config.lock().unwrap();
        cfg.sync_active_to_profile();
        cfg.load_profile(&name);
        OverlayStylePayload {
            font_size: cfg.font_size,
            text_color: cfg.text_color.clone(),
            outline_color: cfg.outline_color.clone(),
            outline_width: cfg.outline_width,
            bg_opacity: cfg.bg_opacity,
            characters: cfg.characters.clone(),
            hide_speaker_on_overlay: cfg.hide_speaker_on_overlay,
        }
    };
    state.save_to_disk();
    let _ = app.emit("overlay-style-updated", style_payload);
    state.snapshot()
}

#[tauri::command]
fn create_game_profile(
    app: AppHandle,
    state: State<'_, Arc<SharedState>>,
    name: String,
    category: String,
) -> AppStateSnapshot {
    let clean = name.trim().to_string();
    if !clean.is_empty() {
        let mut cfg = state.config.lock().unwrap();
        cfg.sync_active_to_profile();
        if !cfg.profiles.contains_key(&clean) {
            let new_profile = GameProfile::for_category(&category, cfg.source_lang.clone());
            cfg.profiles.insert(clean.clone(), new_profile);
        }
        cfg.load_profile(&clean);
    }
    state.save_to_disk();
    let snap = state.snapshot();
    let _ = app.emit(
        "overlay-style-updated",
        OverlayStylePayload {
            font_size: snap.config.font_size,
            text_color: snap.config.text_color.clone(),
            outline_color: snap.config.outline_color.clone(),
            outline_width: snap.config.outline_width,
            bg_opacity: snap.config.bg_opacity,
            characters: snap.config.characters.clone(),
            hide_speaker_on_overlay: snap.config.hide_speaker_on_overlay,
        },
    );
    snap
}

#[tauri::command]
fn delete_game_profile(
    app: AppHandle,
    state: State<'_, Arc<SharedState>>,
    name: String,
) -> AppStateSnapshot {
    {
        let mut cfg = state.config.lock().unwrap();
        if cfg.profiles.len() > 1 {
            cfg.profiles.remove(&name);
            if cfg.active_profile == name {
                if let Some(first_key) = cfg.profiles.keys().next().cloned() {
                    cfg.load_profile(&first_key);
                }
            }
        }
    }
    state.save_to_disk();
    let snap = state.snapshot();
    let _ = app.emit(
        "overlay-style-updated",
        OverlayStylePayload {
            font_size: snap.config.font_size,
            text_color: snap.config.text_color.clone(),
            outline_color: snap.config.outline_color.clone(),
            outline_width: snap.config.outline_width,
            bg_opacity: snap.config.bg_opacity,
            characters: snap.config.characters.clone(),
            hide_speaker_on_overlay: snap.config.hide_speaker_on_overlay,
        },
    );
    snap
}

#[tauri::command]
fn set_overlay_unlocked(app: AppHandle, unlocked: bool) -> bool {
    if let Some(overlay) = app.get_webview_window("overlay") {
        let _ = overlay.set_ignore_cursor_events(!unlocked);
        if unlocked {
            let _ = overlay.set_focus();
        }
    }
    let _ = app.emit("overlay-lock-changed", unlocked);
    unlocked
}

#[tauri::command]
fn toggle_running(app: AppHandle, state: State<'_, Arc<SharedState>>) -> bool {
    let next = !state.is_running();
    state.set_running(next);
    let state_bg = state.inner().clone();
    let app_bg = app.clone();
    if next {
        tauri::async_runtime::spawn(async move {
            translator::warm_ollama_model(&state_bg, &app_bg).await;
        });
    } else {
        state.save_to_disk();
        tauri::async_runtime::spawn(async move {
            let _ = translator::summarize_story_for_active_profile(&state_bg, &app_bg).await;
        });
    }
    next
}

#[tauri::command]
async fn summarize_story_now(
    app: AppHandle,
    state: State<'_, Arc<SharedState>>,
) -> Result<String, String> {
    translator::summarize_story_for_active_profile(state.inner(), &app).await
}

#[tauri::command]
fn clear_story_memory(state: State<'_, Arc<SharedState>>) {
    let log_path = {
        let mut cfg = state.config.lock().unwrap();
        let p = state.game_log_path(&cfg.active_profile);
        cfg.story_summary.clear();
        cfg.recent_log.clear();
        cfg.sync_active_to_profile();
        p
    };
    let _ = std::fs::remove_file(log_path);
    state.save_to_disk();
}

#[tauri::command]
fn open_game_log(state: State<'_, Arc<SharedState>>) -> Result<(), String> {
    let active = {
        let cfg = state.config.lock().unwrap();
        cfg.active_profile.clone()
    };
    let path = state.game_log_path(&active);
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let target = if path.exists() {
        path
    } else {
        path.parent().unwrap_or(&path).to_path_buf()
    };
    std::process::Command::new("explorer")
        .arg(target)
        .spawn()
        .map_err(|e| format!("ไม่สามารถเปิดไฟล์ Log ได้: {e}"))?;
    Ok(())
}

#[tauri::command]
fn list_open_windows() -> Vec<String> {
    capture::list_visible_windows()
}

#[tauri::command]
fn set_target_window(state: State<'_, Arc<SharedState>>, target_window: String) {
    {
        let mut cfg = state.config.lock().unwrap();
        cfg.target_window = target_window;
        cfg.sync_active_to_profile();
    }
    state.save_to_disk();
}

#[tauri::command]
fn test_overlay(app: AppHandle) {
    let _ = app.emit(
        "subtitle-updated",
        SubtitlePayload {
            ocr: "Maria\nTest subtitle from WaveTranslate".to_string(),
            speaker: Some("ป้ามาเรีย".to_string()),
            speaker_color: Some("#f472b6".to_string()),
            translated: "ทดสอบซับไตเติลภาษาไทย: ชื่ออยู่ด้านบน คำบรรยายอยู่ด้านล่างชัดเจน!".to_string(),
        },
    );
}

#[derive(Debug, Clone, Serialize)]
struct UpdateInfo {
    has_update: bool,
    current_version: String,
    latest_version: String,
    release_notes: String,
    download_url: String,
    release_url: String,
}

fn parse_semver(v: &str) -> (u32, u32, u32) {
    let clean = v.trim().trim_start_matches('v').split('-').next().unwrap_or("0.0.0");
    let mut parts = clean.split('.').map(|s| s.parse::<u32>().unwrap_or(0));
    (
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    )
}

#[tauri::command]
async fn check_for_updates() -> Result<UpdateInfo, String> {
    let current_version = env!("CARGO_PKG_VERSION").to_string();
    if GITHUB_REPO.starts_with("YOUR_GITHUB_USERNAME") {
        return Err("ยังไม่ได้ตั้งค่า GITHUB_REPO ใน main.rs".to_string());
    }

    let url = format!("https://api.github.com/repos/{GITHUB_REPO}/releases/latest");
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(5))
        .build()
        .map_err(|e| format!("Client error: {e}"))?;

    let resp = client
        .get(&url)
        .header("User-Agent", "AutoSubScreen-Realtime")
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| format!("ไม่สามารถเช็กอัปเดตได้: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("GitHub API status: {}", resp.status()));
    }

    let json: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| format!("Invalid GitHub JSON: {e}"))?;

    let tag = json["tag_name"].as_str().unwrap_or("0.0.0");
    let latest_version = tag.trim_start_matches('v').to_string();
    let has_update = parse_semver(&latest_version) > parse_semver(&current_version);
    let release_notes = json["body"]
        .as_str()
        .unwrap_or("ไม่มีรายละเอียดเพิ่มเติม")
        .to_string();
    let release_url = json["html_url"]
        .as_str()
        .unwrap_or("")
        .to_string();

    let download_url = json["assets"]
        .as_array()
        .and_then(|assets| {
            assets.iter().find_map(|a| {
                let name = a["name"].as_str().unwrap_or("").to_lowercase();
                if name.ends_with(".exe") || name.ends_with(".msi") {
                    a["browser_download_url"].as_str().map(|s| s.to_string())
                } else {
                    None
                }
            })
        })
        .unwrap_or_else(|| release_url.clone());

    Ok(UpdateInfo {
        has_update,
        current_version,
        latest_version,
        release_notes,
        download_url,
        release_url,
    })
}

#[tauri::command]
fn open_external_url(url: String) -> Result<(), String> {
    if !url.starts_with("https://") {
        return Err("อนุญาตเฉพาะลิงก์ https:// เท่านั้น".to_string());
    }
    std::process::Command::new("cmd")
        .args(["/C", "start", "", &url])
        .spawn()
        .map_err(|e| format!("ไม่สามารถเปิดเบราว์เซอร์ได้: {e}"))?;
    Ok(())
}

#[tauri::command]
async fn list_ollama_models(local_url: String) -> Result<Vec<String>, String> {
    let base = local_url
        .trim()
        .trim_end_matches("/api/chat")
        .trim_end_matches("/api/generate")
        .trim_end_matches('/');
    let tags_url = format!("{base}/api/tags");

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(3))
        .build()
        .map_err(|e| format!("Client error: {e}"))?;

    let resp = client
        .get(&tags_url)
        .send()
        .await
        .map_err(|_| "ไม่สามารถเชื่อมต่อ Ollama ได้ (กรุณาเปิดแอป Ollama ก่อน)".to_string())?;

    if !resp.status().is_success() {
        return Err(format!("Ollama error: {}", resp.status()));
    }

    let json: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| format!("Invalid JSON from Ollama: {e}"))?;

    let models = json["models"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|m| m["name"].as_str().map(|s| s.to_string()))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();

    Ok(models)
}

#[tauri::command]
async fn open_roi_selector(app: AppHandle) -> Result<(), String> {
    if let Some(existing) = app.get_webview_window("roi-selector") {
        let _ = existing.set_focus();
        return Ok(());
    }

    let win = WebviewWindowBuilder::new(&app, "roi-selector", WebviewUrl::App("roi.html".into()))
        .title("Select Subtitle Area")
        .maximized(true)
        .transparent(true)
        .decorations(false)
        .always_on_top(true)
        .focused(true)
        .skip_taskbar(true)
        .build()
        .map_err(|e| format!("Failed to open ROI selector: {e}"))?;

    let win_clone = win.clone();
    win.on_window_event(move |event| {
        if let tauri::WindowEvent::Focused(false) = event {
            let _ = win_clone.close();
        }
    });

    Ok(())
}

#[tauri::command]
fn cancel_roi_selection(app: AppHandle) {
    if let Some(win) = app.get_webview_window("roi-selector") {
        let _ = win.close();
    }
}

#[tauri::command]
fn set_roi(app: AppHandle, state: State<'_, Arc<SharedState>>, roi: Roi) {
    {
        let mut cfg = state.config.lock().unwrap();
        cfg.roi = Some(roi);
        cfg.sync_active_to_profile();
    }
    state.save_to_disk();
    let _ = app.emit("roi-updated", roi);

    if let Some(win) = app.get_webview_window("roi-selector") {
        let _ = win.close();
    }
}

fn main() {
    tauri::Builder::default()
        .setup(|app| {
            let config_dir = app
                .path()
                .app_config_dir()
                .unwrap_or_else(|_| std::env::current_dir().unwrap_or_default());
            let shared_state = SharedState::new(config_dir.join("config.json"));
            app.manage(shared_state.clone());

            // Configure overlay window to be click-through and positioned at bottom center
            if let Some(overlay) = app.get_webview_window("overlay") {
                let _ = overlay.set_ignore_cursor_events(true);
                if let Ok(Some(monitor)) = overlay.current_monitor() {
                    let size = monitor.size();
                    let scale = monitor.scale_factor();
                    let phys_w = size.width as f64;
                    let phys_h = size.height as f64;
                    let win_w = (1280.0 * scale).min(phys_w);
                    let win_h = 220.0 * scale;
                    let x = ((phys_w - win_w) / 2.0) as i32;
                    let y = (phys_h - win_h) as i32;
                    let _ = overlay.set_position(tauri::PhysicalPosition::new(x, y));
                }
            }

            // Start async translator + capture pipeline
            let (tx, rx) = tokio::sync::mpsc::channel::<String>(2);
            let app_handle = app.handle().clone();
            let translator_state = shared_state.clone();
            tauri::async_runtime::spawn(async move {
                translator::run_translator_loop(rx, translator_state, app_handle).await;
            });

            capture::spawn_capture_thread(shared_state, tx);

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_app_state,
            save_config,
            switch_game_profile,
            create_game_profile,
            delete_game_profile,
            set_overlay_unlocked,
            toggle_running,
            summarize_story_now,
            clear_story_memory,
            open_game_log,
            list_open_windows,
            set_target_window,
            test_overlay,
            list_ollama_models,
            check_for_updates,
            open_external_url,
            open_roi_selector,
            cancel_roi_selection,
            set_roi
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
