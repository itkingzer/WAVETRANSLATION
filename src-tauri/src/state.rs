use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct Roi {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

fn default_font_size() -> u32 {
    28
}
fn default_text_color() -> String {
    "#ffffff".to_string()
}
fn default_outline_color() -> String {
    "#000000".to_string()
}
fn default_outline_width() -> u8 {
    2
}
fn default_bg_opacity() -> u8 {
    72
}

fn default_active_profile() -> String {
    "เกมทั่วไป".to_string()
}
fn default_category() -> String {
    "adult".to_string()
}
fn default_mc_gender() -> String {
    "male".to_string()
}
fn default_char_gender() -> String {
    "female".to_string()
}
fn default_hide_speaker() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CharacterProfile {
    pub source_name: String,
    pub thai_name: String,
    pub relation: String,
    pub color: String,
    #[serde(default = "default_char_gender")]
    pub gender: String,
    #[serde(default)]
    pub self_pronoun: String,
    #[serde(default)]
    pub call_mc: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameProfile {
    #[serde(default = "default_category")]
    pub category: String,
    #[serde(default = "default_mc_gender")]
    pub mc_gender: String,
    pub source_lang: String,
    pub game_tone: String,
    pub glossary: String,
    pub roi: Option<Roi>,
    #[serde(default)]
    pub target_window: String,
    #[serde(default)]
    pub characters: Vec<CharacterProfile>,
    #[serde(default)]
    pub story_summary: String,
    #[serde(default)]
    pub recent_log: Vec<(String, String)>,
}

impl Default for GameProfile {
    fn default() -> Self {
        Self {
            category: default_category(),
            mc_gender: default_mc_gender(),
            source_lang: "en-US".to_string(),
            game_tone: "Adult Visual Novel (18+), natural uncensored emotional dialogue".to_string(),
            glossary: String::new(),
            roi: None,
            target_window: String::new(),
            characters: Vec::new(),
            story_summary: String::new(),
            recent_log: Vec::new(),
        }
    }
}

impl GameProfile {
    pub fn for_category(category: &str, source_lang: String) -> Self {
        let game_tone = match category {
            "general" => "Video game (Action / RPG), concise and natural Thai subtitles",
            "vn" => "Visual Novel, natural emotional character dialogue",
            _ => "Adult Visual Novel (18+), natural uncensored emotional dialogue",
        };
        Self {
            category: category.to_string(),
            mc_gender: default_mc_gender(),
            source_lang,
            game_tone: game_tone.to_string(),
            glossary: String::new(),
            roi: None,
            target_window: String::new(),
            characters: Vec::new(),
            story_summary: String::new(),
            recent_log: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub provider: String,
    #[serde(default = "default_category")]
    pub category: String,
    #[serde(default = "default_mc_gender")]
    pub mc_gender: String,
    #[serde(default = "default_hide_speaker")]
    pub hide_speaker_on_overlay: bool,
    pub source_lang: String,
    pub model_name: String,
    pub api_key: String,
    pub local_url: String,
    pub local_model: String,
    pub stability_ms: u64,
    pub game_tone: String,
    pub glossary: String,
    pub roi: Option<Roi>,
    #[serde(default)]
    pub target_window: String,
    #[serde(default = "default_font_size")]
    pub font_size: u32,
    #[serde(default = "default_text_color")]
    pub text_color: String,
    #[serde(default = "default_outline_color")]
    pub outline_color: String,
    #[serde(default = "default_outline_width")]
    pub outline_width: u8,
    #[serde(default = "default_bg_opacity")]
    pub bg_opacity: u8,
    #[serde(default)]
    pub characters: Vec<CharacterProfile>,
    #[serde(default)]
    pub story_summary: String,
    #[serde(default)]
    pub recent_log: Vec<(String, String)>,
    #[serde(default = "default_active_profile")]
    pub active_profile: String,
    #[serde(default)]
    pub profiles: HashMap<String, GameProfile>,
}

impl Default for AppConfig {
    fn default() -> Self {
        let active_name = default_active_profile();
        let mut profiles = HashMap::new();
        profiles.insert(active_name.clone(), GameProfile::default());
        Self {
            provider: "ollama".to_string(),
            category: default_category(),
            mc_gender: default_mc_gender(),
            hide_speaker_on_overlay: default_hide_speaker(),
            source_lang: "en-US".to_string(),
            model_name: "gemini-2.5-flash".to_string(),
            api_key: std::env::var("GEMINI_API_KEY").unwrap_or_default(),
            local_url: "http://localhost:11434/api/chat".to_string(),
            local_model: "huihui_ai/qwen2.5-abliterate:7b".to_string(),
            stability_ms: 180,
            game_tone: "Visual Novel (Ren'Py), natural emotional character dialogue".to_string(),
            glossary: String::new(),
            roi: None,
            target_window: String::new(),
            font_size: default_font_size(),
            text_color: default_text_color(),
            outline_color: default_outline_color(),
            outline_width: default_outline_width(),
            bg_opacity: default_bg_opacity(),
            characters: Vec::new(),
            story_summary: String::new(),
            recent_log: Vec::new(),
            active_profile: active_name,
            profiles,
        }
    }
}

impl AppConfig {
    pub fn sync_active_to_profile(&mut self) {
        if self.active_profile.trim().is_empty() {
            self.active_profile = default_active_profile();
        }
        let profile = GameProfile {
            category: self.category.clone(),
            mc_gender: self.mc_gender.clone(),
            source_lang: self.source_lang.clone(),
            game_tone: self.game_tone.clone(),
            glossary: self.glossary.clone(),
            roi: self.roi,
            target_window: self.target_window.clone(),
            characters: self.characters.clone(),
            story_summary: self.story_summary.clone(),
            recent_log: self.recent_log.clone(),
        };
        self.profiles.insert(self.active_profile.clone(), profile);
    }

    pub fn load_profile(&mut self, name: &str) {
        if let Some(p) = self.profiles.get(name).cloned() {
            self.active_profile = name.to_string();
            self.category = p.category;
            self.mc_gender = p.mc_gender;
            self.source_lang = p.source_lang;
            self.game_tone = p.game_tone;
            self.glossary = p.glossary;
            self.roi = p.roi;
            self.target_window = p.target_window;
            self.characters = p.characters;
            self.story_summary = p.story_summary;
            self.recent_log = p.recent_log;
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct AppStateSnapshot {
    pub config: AppConfig,
    pub running: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct SubtitlePayload {
    pub ocr: String,
    pub speaker: Option<String>,
    pub speaker_color: Option<String>,
    pub translated: String,
}

pub struct SharedState {
    pub config: Mutex<AppConfig>,
    pub running: AtomicBool,
    pub config_path: PathBuf,
}

impl SharedState {
    pub fn new(config_path: PathBuf) -> Arc<Self> {
        let mut config = Self::load_from_disk(&config_path).unwrap_or_default();
        if config.profiles.is_empty() || !config.profiles.contains_key(&config.active_profile) {
            config.sync_active_to_profile();
        }
        Arc::new(Self {
            config: Mutex::new(config),
            running: AtomicBool::new(false),
            config_path,
        })
    }

    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::Relaxed)
    }

    pub fn set_running(&self, val: bool) {
        self.running.store(val, Ordering::Relaxed);
    }

    pub fn snapshot(&self) -> AppStateSnapshot {
        let cfg = self.config.lock().unwrap().clone();
        AppStateSnapshot {
            config: cfg,
            running: self.is_running(),
        }
    }

    pub fn save_to_disk(&self) {
        let cfg = self.config.lock().unwrap().clone();
        if let Some(parent) = self.config_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(&cfg) {
            let _ = fs::write(&self.config_path, json);
        }
    }

    pub fn game_log_path(&self, profile_name: &str) -> PathBuf {
        let base_dir = self
            .config_path
            .parent()
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| PathBuf::from("."));
        let safe_name: String = profile_name
            .chars()
            .map(|c| {
                if c.is_alphanumeric() || c == '-' || c == '_' || ('\u{0E00}'..='\u{0E7F}').contains(&c) {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let file_stem = if safe_name.trim_matches('_').is_empty() {
            "default".to_string()
        } else {
            safe_name
        };
        base_dir.join("logs").join(format!("{file_stem}.txt"))
    }

    pub fn append_game_log(&self, profile_name: &str, ocr: &str, translated: &str) {
        let path = self.game_log_path(profile_name);
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&path) {
            let _ = writeln!(file, "[OCR] {ocr}\n[TH ] {translated}\n---");
        }
    }

    fn load_from_disk(path: &PathBuf) -> Option<AppConfig> {
        let raw = fs::read_to_string(path).ok()?;
        serde_json::from_str::<AppConfig>(&raw).ok()
    }
}
