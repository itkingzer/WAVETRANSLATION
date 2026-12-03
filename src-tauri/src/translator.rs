use crate::state::{SharedState, SubtitlePayload};
use lru::LruCache;
use reqwest::Client;
use serde_json::json;
use std::collections::VecDeque;
use std::num::NonZeroUsize;
use std::sync::Arc;
use strsim::normalized_levenshtein;
use tauri::{AppHandle, Emitter};
use tokio::sync::mpsc::Receiver;

const MAX_CONTEXT_LINES: usize = 3;
const MAX_RECENT_LOG: usize = 16;
const SUMMARIZE_EVERY_N_LINES: usize = 8;
const CACHE_CAPACITY: usize = 200;
const SIMILARITY_SKIP_THRESHOLD: f64 = 0.90;

pub async fn run_translator_loop(
    mut rx: Receiver<String>,
    state: Arc<SharedState>,
    app: AppHandle,
) {
    let client = Client::new();
    let mut cache: LruCache<String, String> =
        LruCache::new(NonZeroUsize::new(CACHE_CAPACITY).unwrap());
    let mut context: VecDeque<(String, String)> = VecDeque::with_capacity(MAX_CONTEXT_LINES);
    let mut last_profile = String::new();
    let mut last_ocr = String::new();
    let mut lines_since_summary: usize = 0;

    while let Some(ocr_text) = rx.recv().await {
        if ocr_text.is_empty() || !state.is_running() {
            continue;
        }

        // Reload saved context when profile changes or on first run
        {
            let cfg = state.config.lock().unwrap();
            if cfg.active_profile != last_profile {
                last_profile = cfg.active_profile.clone();
                context.clear();
                let start = cfg.recent_log.len().saturating_sub(MAX_CONTEXT_LINES);
                for pair in &cfg.recent_log[start..] {
                    context.push_back(pair.clone());
                }
                cache.clear();
                lines_since_summary = 0;
            }
        }

        // Skip near-identical OCR jitter (e.g., punctuation flicker)
        if !last_ocr.is_empty()
            && normalized_levenshtein(&last_ocr, &ocr_text) >= SIMILARITY_SKIP_THRESHOLD
        {
            continue;
        }
        last_ocr = ocr_text.clone();

        // Check LRU cache first (0 ms)
        if let Some(cached) = cache.get(&ocr_text) {
            let (sp, sp_col, _, _) = split_known_speaker(&ocr_text, &cfg_snapshot(&state).characters);
            let _ = app.emit(
                "subtitle-updated",
                SubtitlePayload {
                    ocr: ocr_text,
                    speaker: sp,
                    speaker_color: sp_col,
                    translated: cached.clone(),
                },
            );
            continue;
        }

        let cfg = state.config.lock().unwrap().clone();
        let combined_glossary = build_combined_glossary(&cfg.characters, &cfg.glossary);

        // Separate speaker name (top line / prefix) from dialogue (bottom lines) BEFORE LLM
        let (locked_speaker, speaker_color, speaker_profile, clean_dialogue) =
            split_known_speaker(&ocr_text, &cfg.characters);

        let _ = app.emit(
            "subtitle-updated",
            SubtitlePayload {
                ocr: ocr_text.clone(),
                speaker: locked_speaker.clone(),
                speaker_color: speaker_color.clone(),
                translated: "⏳ กำลังแปล...".to_string(),
            },
        );

        let translation_result = if cfg.provider == "ollama" {
            translate_ollama(
                &client,
                &cfg.local_url,
                &cfg.local_model,
                &cfg.category,
                &cfg.mc_gender,
                &cfg.source_lang,
                &cfg.game_tone,
                &combined_glossary,
                &cfg.story_summary,
                locked_speaker.as_deref(),
                speaker_profile.as_ref(),
                &context,
                &clean_dialogue,
            )
            .await
        } else if cfg.api_key.trim().is_empty() {
            let _ = app.emit(
                "subtitle-updated",
                SubtitlePayload {
                    ocr: ocr_text,
                    speaker: None,
                    speaker_color: None,
                    translated: "[กรุณาใส่ Gemini API Key หรือสลับเป็น Local LLM (Ollama) ในหน้า Settings]"
                        .to_string(),
                },
            );
            continue;
        } else {
            translate_gemini(
                &client,
                &cfg.api_key,
                &cfg.model_name,
                &cfg.category,
                &cfg.mc_gender,
                &cfg.source_lang,
                &cfg.game_tone,
                &combined_glossary,
                &cfg.story_summary,
                locked_speaker.as_deref(),
                speaker_profile.as_ref(),
                &context,
                &clean_dialogue,
            )
            .await
        };

        match translation_result {
            Ok(raw_translated) if !raw_translated.is_empty() => {
                let mut translated = clean_translation_output(&raw_translated);
                translated = strip_speaker_prefix(&translated);
                if translated.is_empty() {
                    continue;
                }
                cache.put(ocr_text.clone(), translated.clone());
                if context.len() >= MAX_CONTEXT_LINES {
                    context.pop_front();
                }
                let context_entry = match &locked_speaker {
                    Some(sp) => format!("{sp}: {translated}"),
                    None => translated.clone(),
                };
                context.push_back((ocr_text.clone(), context_entry.clone()));

                // Persist translation log to the active game profile + per-game log file
                let active_name = {
                    let mut cfg_guard = state.config.lock().unwrap();
                    cfg_guard
                        .recent_log
                        .push((ocr_text.clone(), context_entry.clone()));
                    if cfg_guard.recent_log.len() > MAX_RECENT_LOG {
                        let excess = cfg_guard.recent_log.len() - MAX_RECENT_LOG;
                        cfg_guard.recent_log.drain(0..excess);
                    }
                    cfg_guard.sync_active_to_profile();
                    cfg_guard.active_profile.clone()
                };
                state.append_game_log(&active_name, &ocr_text, &context_entry);
                lines_since_summary += 1;
                if lines_since_summary >= SUMMARIZE_EVERY_N_LINES {
                    lines_since_summary = 0;
                    let state_bg = state.clone();
                    let app_bg = app.clone();
                    tokio::spawn(async move {
                        let _ = summarize_story_for_active_profile(&state_bg, &app_bg).await;
                    });
                } else if lines_since_summary % 3 == 0 {
                    state.save_to_disk();
                }

                let _ = app.emit(
                    "subtitle-updated",
                    SubtitlePayload {
                        ocr: ocr_text,
                        speaker: locked_speaker,
                        speaker_color,
                        translated,
                    },
                );
            }
            Ok(_) => {}
            Err(err) => {
                eprintln!("Translation error: {err}");
                let _ = app.emit(
                    "subtitle-updated",
                    SubtitlePayload {
                        ocr: ocr_text,
                        speaker: None,
                        speaker_color: None,
                        translated: format!("[แปลไม่ได้: {err}]"),
                    },
                );
            }
        }
    }
}

fn cfg_snapshot(state: &Arc<SharedState>) -> crate::state::AppConfig {
    state.config.lock().unwrap().clone()
}

fn looks_like_speaker_line(line: &str) -> bool {
    let t = line.trim();
    if t.is_empty() || t.len() > 28 {
        return false;
    }
    if t.ends_with(['.', '?', '!', ',', ';', '…']) {
        return false;
    }
    t.split_whitespace().count() <= 3
}

fn match_character<'a>(
    raw: &str,
    characters: &'a [crate::state::CharacterProfile],
) -> Option<&'a crate::state::CharacterProfile> {
    let key = raw.trim();
    if key.is_empty() {
        return None;
    }
    characters
        .iter()
        .find(|c| !c.source_name.trim().is_empty() && c.source_name.trim().eq_ignore_ascii_case(key))
}

fn split_known_speaker(
    text: &str,
    characters: &[crate::state::CharacterProfile],
) -> (
    Option<String>,
    Option<String>,
    Option<crate::state::CharacterProfile>,
    String,
) {
    let trimmed = text.trim();

    // 1. Multi-line OCR (e.g. Ren'Py: line 0 is speaker name, lines 1.. are dialogue)
    let lines: Vec<&str> = trimmed
        .lines()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty())
        .collect();
    if lines.len() >= 2 {
        let first = lines[0].trim_end_matches([':', '：']).trim();
        if let Some(matched) = match_character(first, characters) {
            let thai_name = if matched.thai_name.trim().is_empty() {
                first.to_string()
            } else {
                matched.thai_name.trim().to_string()
            };
            let rest = lines[1..].join(" ");
            return (
                Some(thai_name),
                Some(matched.color.clone()),
                Some(matched.clone()),
                rest,
            );
        }
        if looks_like_speaker_line(first) {
            let rest = lines[1..].join(" ");
            return (Some(first.to_string()), None, None, rest);
        }
    }

    let flat = lines.join(" ");

    // 2. Single-line "Speaker: dialogue" or "Speaker：dialogue"
    if let Some(idx) = flat.find([':', '：']) {
        if idx > 0 && idx <= 32 {
            let raw_speaker = flat[..idx].trim();
            let rest = flat[idx + flat[idx..].chars().next().map_or(1, |c| c.len_utf8())..].trim();
            if !rest.is_empty() {
                if let Some(matched) = match_character(raw_speaker, characters) {
                    let thai_name = if matched.thai_name.trim().is_empty() {
                        raw_speaker.to_string()
                    } else {
                        matched.thai_name.trim().to_string()
                    };
                    return (
                        Some(thai_name),
                        Some(matched.color.clone()),
                        Some(matched.clone()),
                        rest.to_string(),
                    );
                }
                if looks_like_speaker_line(raw_speaker) {
                    return (Some(raw_speaker.to_string()), None, None, rest.to_string());
                }
            }
        }
    }

    // 3. Single-line space-joined known character name: "Maria Come closer..."
    let lower = flat.to_lowercase();
    for c in characters {
        let src = c.source_name.trim();
        if src.is_empty() {
            continue;
        }
        let src_lower = src.to_lowercase();
        if lower.starts_with(&src_lower) && flat.len() > src.len() {
            let after = &flat[src.len()..];
            if after.starts_with(char::is_whitespace) {
                let rest = after.trim();
                if !rest.is_empty() {
                    let thai_name = if c.thai_name.trim().is_empty() {
                        src.to_string()
                    } else {
                        c.thai_name.trim().to_string()
                    };
                    return (
                        Some(thai_name),
                        Some(c.color.clone()),
                        Some(c.clone()),
                        rest.to_string(),
                    );
                }
            }
        }
    }

    (None, None, None, flat)
}

fn clean_translation_output(raw: &str) -> String {
    let mut s = raw.trim().to_string();

    // Remove trailing parenthesized Latin romanization like " (Hēn pokkati...)"
    while s.ends_with(')') {
        if let Some(open_idx) = s.rfind('(') {
            let inside = &s[open_idx + 1..s.len() - 1];
            let has_thai = inside.chars().any(|c| ('\u{0E00}'..='\u{0E7F}').contains(&c));
            if !has_thai && !inside.is_empty() {
                s = s[..open_idx].trim().to_string();
                continue;
            }
        }
        break;
    }

    // Strip leading bullet/dash and surrounding quotes
    s = s.trim_start_matches(['-', '•', ' ']).trim().to_string();
    if (s.starts_with('"') && s.ends_with('"')) || (s.starts_with('\'') && s.ends_with('\'')) {
        if s.len() >= 2 {
            s = s[1..s.len() - 1].trim().to_string();
        }
    }
    s
}

fn strip_speaker_prefix(text: &str) -> String {
    let trimmed = text.trim();
    if let Some(idx) = trimmed.find([':', '：']) {
        if idx > 0 && idx <= 32 {
            let before = trimmed[..idx].trim();
            let after = trimmed[idx + trimmed[idx..].chars().next().map_or(1, |c| c.len_utf8())..].trim();
            if !after.is_empty() && !before.contains(' ') {
                return after.to_string();
            }
            if !after.is_empty() && before.split_whitespace().count() <= 3 {
                return after.to_string();
            }
        }
    }
    trimmed.to_string()
}

fn build_combined_glossary(
    characters: &[crate::state::CharacterProfile],
    extra_glossary: &str,
) -> String {
    let mut lines: Vec<String> = characters
        .iter()
        .filter(|c| !c.source_name.trim().is_empty() || !c.thai_name.trim().is_empty())
        .map(|c| {
            let gender_label = if c.gender == "male" {
                "Male (ชาย)"
            } else {
                "Female (หญิง)"
            };
            let mut parts = vec![format!("Gender: {gender_label}")];
            if !c.relation.trim().is_empty() {
                parts.push(format!("Relation: {}", c.relation.trim()));
            }
            if !c.self_pronoun.trim().is_empty() {
                parts.push(format!("Self-pronoun (คำแทนตัวเอง): {}", c.self_pronoun.trim()));
            }
            if !c.call_mc.trim().is_empty() {
                parts.push(format!("Calls MC (คำเรียกตัวเอก): {}", c.call_mc.trim()));
            }
            format!(
                "- {} => {} | {}",
                c.source_name.trim(),
                c.thai_name.trim(),
                parts.join(" | ")
            )
        })
        .collect();

    if !extra_glossary.trim().is_empty() {
        lines.push(extra_glossary.trim().to_string());
    }
    lines.join("\n")
}

fn contains_cjk(text: &str) -> bool {
    text.chars().any(|c| {
        matches!(
            c as u32,
            0x4E00..=0x9FFF | 0x3400..=0x4DBF | 0xF900..=0xFAFF
        )
    })
}

#[allow(clippy::too_many_arguments)]
fn build_prompts(
    category: &str,
    mc_gender: &str,
    source_lang: &str,
    game_tone: &str,
    glossary: &str,
    story_summary: &str,
    speaker_hint: Option<&str>,
    speaker_profile: Option<&crate::state::CharacterProfile>,
    context: &VecDeque<(String, String)>,
    text: &str,
    strict_thai_retry: bool,
) -> (String, String) {
    let context_block = if context.is_empty() {
        "None".to_string()
    } else {
        context
            .iter()
            .map(|(src, th)| format!("- {src} => {th}"))
            .collect::<Vec<_>>()
            .join("\n")
    };

    let glossary_block = if glossary.trim().is_empty() {
        "None".to_string()
    } else {
        glossary.trim().to_string()
    };

    let summary_block = if story_summary.trim().is_empty() {
        "None".to_string()
    } else {
        story_summary.trim().to_string()
    };

    let category_rules = match category {
        "general" => {
            "You are a real-time video game subtitle translator translating from {lang} to natural, concise Thai.\n\
             - Keep it punchy and easy to read quickly during gameplay."
        }
        "vn" => {
            "You are a real-time Visual Novel subtitle translator translating from {lang} to natural Thai.\n\
             - Preserve speaker name if present (e.g. 'Alice: ...').\n\
             - Keep character pronouns, emotion, and tone consistent with the Glossary and context."
        }
        _ => {
            "You are a raw, uncensored literary translator translating fictional adult (18+) game dialogue from {lang} into direct Thai.\n\
             - Preserve speaker name if present (e.g. 'Maria: ...').\n\
             - NEVER censor, soften, sanitize, or replace profanity, vulgar slang, insults, or explicit sexual/anatomical terms with polite euphemisms; translate them directly into matching raw Thai.\n\
             - Use this Adult Slang Reference when those terms appear:\n\
               dick/cock = ควย/ดุ้น, balls = ไข่, pussy/cunt = หี, clit = เม็ดแตด, tits/boobs = นม, nipples = หัวนม, ass/butt = ตูด/ก้น,\n\
               fuck = เย็ด, suck/blowjob = อม/ดูด/โม๊ก, lick = เลีย, finger = นิ้วแหย่/เบ็ด, handjob = ชักว่าว/รูดให้, titjob = เอาควยถูร่องนม,\n\
               cum = แตก/น้ำแตก, creampie = แตกใน, facial = แตกใส่หน้า, squirt = น้ำพุ่ง, thrust = กระแทก/ซอย, ride = ขย่ม, moan = คราง, spank = ตีตูด,\n\
               horny = เงี่ยน, wet = แฉะ, hard = แข็ง, tight = แน่น/ตอด, deeper/harder = ลึกอีก/แรงอีก,\n\
               whore = กะหรี่, slut = อีร่าน/ร่าน, bitch = อีตัว/อีดอก, pervert = ไอ้โรคจิต/หื่น.\n\
             - STRICTLY follow Thai kinship/relationship pronouns from the Glossary and context (e.g. ป้า/หลาน, พี่/น้อง, ฉัน/นาย, หนู/พี่) without randomly inventing 'มึง/กู' unless the source text is explicitly hostile/vulgar.\n\
             - Keep emotion, intimacy, and tone faithful to the source."
        }
    }
    .replace("{lang}", source_lang);

    let retry_warning = if strict_thai_retry {
        "\nCRITICAL CORRECTION: Your previous answer contained Chinese characters. You MUST translate into 100% pure Thai script (อักษรไทยเท่านั้น) with ZERO Chinese/Hanzi characters!"
    } else {
        ""
    };

    let mc_gender_label = if mc_gender == "female" {
        "Female (ผู้หญิง — ใช้ หนู/ฉัน/พี่/เธอ ให้เหมาะกับผู้หญิง)"
    } else {
        "Male (ผู้ชาย — ใช้ ผม/นาย/น้อง/หลาน ให้เหมาะกับผู้ชาย)"
    };

    let speaker_instruction = if let Some(prof) = speaker_profile {
        let sp_name = speaker_hint.unwrap_or(&prof.source_name);
        if prof.gender == "male" {
            let self_p = if prof.self_pronoun.trim().is_empty() { "ผม/ฉัน" } else { prof.self_pronoun.trim() };
            let call_p = if prof.call_mc.trim().is_empty() { "เธอ/คุณ" } else { prof.call_mc.trim() };
            format!(
                "ผู้พูดตอนนี้: {sp_name} (ผู้ชาย — ใช้คำแทนตัวเองว่า \"{self_p}\" ห้ามใช้ หนู/ค่ะ; เรียกอีกฝ่ายว่า \"{call_p}\")\n"
            )
        } else {
            let self_p = if prof.self_pronoun.trim().is_empty() { "ฉัน/หนู" } else { prof.self_pronoun.trim() };
            let call_p = if prof.call_mc.trim().is_empty() { "เธอ/นาย" } else { prof.call_mc.trim() };
            format!(
                "ผู้พูดตอนนี้: {sp_name} (ผู้หญิง — ใช้คำแทนตัวเองว่า \"{self_p}\" ห้ามใช้ ผม/ครับ/นาย แทนตัวเองเด็ดขาด!; เรียกอีกฝ่ายว่า \"{call_p}\")\n"
            )
        }
    } else if let Some(name) = speaker_hint {
        format!("ผู้พูดตอนนี้: {name}\n")
    } else {
        String::new()
    };

    let system_prompt = format!(
        "{category_rules}\n\
         Protagonist (MC) Gender: {mc_gender_label}\n\
         Game Setting/Tone: {game_tone}\n\
         Story Memory (what happened so far):\n{summary_block}\n\
         Characters & Pronouns:\n{glossary_block}\n\n\
         STRICT OUTPUT RULES:\n\
         - Output ONLY natural Thai script (ภาษาไทย). NEVER output English explanations, romanization/pronunciation, Chinese characters (汉字/中文), or notes.\n\
         - CRITICAL THAI PRONOUNS: Match first-person pronouns (I/me/my) and ending particles to the speaker's gender! A female speaker MUST NEVER use ผม, ครับ, or นาย for herself.\n\
         - NEVER translate proper names of people or places by their dictionary meaning! Always transliterate them phonetically into Thai (e.g. Grace -> เกรซ, Summer -> ซัมเมอร์, Emma -> เอ็มม่า) or use the Glossary name.\n\
         - Output ONLY the Thai translation of the current line.{retry_warning}"
    );

    let user_prompt = if context.is_empty() {
        format!("{speaker_instruction}Translate into natural Thai:\n{text}")
    } else {
        format!(
            "Recent dialogue for context only (do NOT re-translate):\n{context_block}\n\n\
             {speaker_instruction}Translate ONLY this line into natural Thai:\n{text}"
        )
    };

    (system_prompt, user_prompt)
}

pub async fn warm_ollama_model(state: &Arc<SharedState>, app: &AppHandle) {
    let cfg = state.config.lock().unwrap().clone();
    if cfg.provider != "ollama" {
        let _ = app.emit(
            "model-status",
            json!({ "ready": true, "message": "✅ Gemini API พร้อมใช้งานแล้ว" }),
        );
        return;
    }

    let _ = app.emit(
        "model-status",
        json!({
            "ready": false,
            "message": format!("⏳ กำลังโหลดโมเดล ({}) เข้าการ์ดจอ...", cfg.local_model)
        }),
    );

    let client = Client::new();
    let body = json!({
        "model": cfg.local_model,
        "keep_alive": "30m",
        "messages": [],
        "options": { "num_ctx": 2048 }
    });

    match client.post(&cfg.local_url).json(&body).send().await {
        Ok(resp) if resp.status().is_success() => {
            let _ = app.emit(
                "model-status",
                json!({
                    "ready": true,
                    "message": format!("✅ โมเดลพร้อมแล้ว ({}) — แปลเรียลไทม์ได้เลย!", cfg.local_model)
                }),
            );
        }
        Ok(resp) => {
            let _ = app.emit(
                "model-status",
                json!({
                    "ready": false,
                    "message": format!("⚠️ โหลดโมเดลไม่สำเร็จ (HTTP {})", resp.status())
                }),
            );
        }
        Err(_) => {
            let _ = app.emit(
                "model-status",
                json!({
                    "ready": false,
                    "message": "⚠️ ยังไม่ได้เปิดแอป Ollama (กรุณาเปิด Ollama ก่อน)"
                }),
            );
        }
    }
}

pub async fn summarize_story_for_active_profile(
    state: &Arc<SharedState>,
    app: &AppHandle,
) -> Result<String, String> {
    let cfg = state.config.lock().unwrap().clone();
    if cfg.recent_log.is_empty() {
        return Ok(cfg.story_summary);
    }

    let log_text = cfg
        .recent_log
        .iter()
        .map(|(_, th)| format!("- {th}"))
        .collect::<Vec<_>>()
        .join("\n");

    let prev = if cfg.story_summary.trim().is_empty() {
        "ยังไม่มี".to_string()
    } else {
        cfg.story_summary.trim().to_string()
    };

    let sys = "คุณคือผู้ช่วยสรุปเนื้อเรื่องเกมสั้นๆ เป็นภาษาไทย 100% (ห้ามใช้ภาษาจีน) สรุปให้กระชับไม่เกิน 3-4 ประโยค โดยระบุว่าใครคุยกับใคร อยู่ที่ไหน และเกิดเหตุการณ์สำคัญอะไรบ้าง";
    let usr = format!("สรุปเดิม:\n{prev}\n\nบทสนทนาล่าสุด:\n{log_text}\n\nอัปเดตสรุปเนื้อเรื่องสั้นๆ เป็นภาษาไทย:");

    let client = Client::new();
    let summary = if cfg.provider == "ollama" {
        let body = json!({
            "model": cfg.local_model,
            "stream": false,
            "keep_alive": "30m",
            "messages": [
                { "role": "system", "content": sys },
                { "role": "user", "content": usr }
            ],
            "options": { "num_ctx": 2048, "temperature": 0.2, "num_predict": 220 }
        });
        let resp = client.post(&cfg.local_url).json(&body).send().await.map_err(|e| e.to_string())?;
        let json: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;
        json["message"]["content"].as_str().unwrap_or("").trim().to_string()
    } else if !cfg.api_key.trim().is_empty() {
        let url = format!(
            "https://generativelanguage.googleapis.com/v1beta/models/{}:generateContent?key={}",
            cfg.model_name, cfg.api_key
        );
        let body = json!({
            "systemInstruction": { "parts": [{ "text": sys }] },
            "contents": [{ "parts": [{ "text": usr }] }],
            "generationConfig": { "temperature": 0.2, "maxOutputTokens": 220 }
        });
        let resp = client.post(&url).json(&body).send().await.map_err(|e| e.to_string())?;
        let json: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;
        json["candidates"][0]["content"]["parts"][0]["text"].as_str().unwrap_or("").trim().to_string()
    } else {
        return Ok(cfg.story_summary);
    };

    if !summary.is_empty() && !contains_cjk(&summary) {
        {
            let mut guard = state.config.lock().unwrap();
            guard.story_summary = summary.clone();
            guard.sync_active_to_profile();
        }
        state.save_to_disk();
        let _ = app.emit("story-summary-updated", summary.clone());
    }

    Ok(summary)
}

#[allow(clippy::too_many_arguments)]
async fn translate_ollama(
    client: &Client,
    local_url: &str,
    model: &str,
    category: &str,
    mc_gender: &str,
    source_lang: &str,
    game_tone: &str,
    glossary: &str,
    story_summary: &str,
    speaker_hint: Option<&str>,
    speaker_profile: Option<&crate::state::CharacterProfile>,
    context: &VecDeque<(String, String)>,
    text: &str,
) -> Result<String, String> {
    let is_typhoon_translate = model.to_lowercase().contains("typhoon-translate");

    for attempt in 0..2 {
        let strict_retry = attempt == 1;
        let messages = if is_typhoon_translate {
            let speaker_rule = speaker_hint
                .map(|s| format!("Speaker is {s}. "))
                .unwrap_or_default();
            let rules = format!(
                "{speaker_rule}MC is {mc_gender}. Tone: {game_tone}. Glossary: {glossary}. Output ONLY natural Thai dialogue."
            );
            let single_turn = format!(
                "Translate the following text into Thai, strictly following the rules below and return only the translated text.\n\
                 Rules: {rules}\n\
                 Source Text: {text}"
            );
            json!([
                { "role": "user", "content": single_turn }
            ])
        } else {
            let (sys, usr) = build_prompts(
                category,
                mc_gender,
                source_lang,
                game_tone,
                glossary,
                story_summary,
                speaker_hint,
                speaker_profile,
                context,
                text,
                strict_retry,
            );
            json!([
                { "role": "system", "content": sys },
                { "role": "user", "content": usr }
            ])
        };

        let body = json!({
            "model": model,
            "stream": false,
            "keep_alive": "30m",
            "messages": messages,
            "options": {
                "num_ctx": 2048,
                "temperature": if strict_retry { 0.1 } else { 0.2 },
                "top_p": 0.9,
                "repeat_penalty": 1.15,
                "num_predict": 100
            }
        });

        let resp = client
            .post(local_url)
            .json(&body)
            .send()
            .await
            .map_err(|e| format!("Ollama request failed (is Ollama running?): {e}"))?;

        if !resp.status().is_success() {
            let status = resp.status();
            let err_text = resp.text().await.unwrap_or_default();
            return Err(format!("Ollama {status}: {err_text}"));
        }

        let json: serde_json::Value = resp
            .json()
            .await
            .map_err(|e| format!("Ollama JSON parse failed: {e}"))?;

        let translated = json["message"]["content"]
            .as_str()
            .unwrap_or("")
            .trim()
            .to_string();

        if !contains_cjk(&translated) || attempt == 1 {
            return Ok(translated);
        }
    }

    Ok(String::new())
}

#[allow(clippy::too_many_arguments)]
async fn translate_gemini(
    client: &Client,
    api_key: &str,
    model: &str,
    category: &str,
    mc_gender: &str,
    source_lang: &str,
    game_tone: &str,
    glossary: &str,
    story_summary: &str,
    speaker_hint: Option<&str>,
    speaker_profile: Option<&crate::state::CharacterProfile>,
    context: &VecDeque<(String, String)>,
    text: &str,
) -> Result<String, String> {
    let url = format!(
        "https://generativelanguage.googleapis.com/v1beta/models/{model}:generateContent?key={api_key}"
    );

    let (sys, usr) = build_prompts(
        category,
        mc_gender,
        source_lang,
        game_tone,
        glossary,
        story_summary,
        speaker_hint,
        speaker_profile,
        context,
        text,
        false,
    );

    let body = json!({
        "systemInstruction": {
            "parts": [{ "text": sys }]
        },
        "contents": [{
            "parts": [{ "text": usr }]
        }],
        "generationConfig": {
            "temperature": 0.2,
            "maxOutputTokens": 256
        }
    });

    let resp = client
        .post(&url)
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("HTTP request failed: {e}"))?;

    if !resp.status().is_success() {
        let status = resp.status();
        let err_text = resp.text().await.unwrap_or_default();
        return Err(format!("Gemini API {status}: {err_text}"));
    }

    let json: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| format!("JSON parse failed: {e}"))?;

    let translated = json["candidates"][0]["content"]["parts"][0]["text"]
        .as_str()
        .unwrap_or("")
        .trim()
        .to_string();

    Ok(translated)
}
