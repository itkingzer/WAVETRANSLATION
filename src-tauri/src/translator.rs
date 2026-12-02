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

const MAX_CONTEXT_LINES: usize = 5;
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
    let mut last_ocr = String::new();

    while let Some(ocr_text) = rx.recv().await {
        if ocr_text.is_empty() || !state.is_running() {
            continue;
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
            let _ = app.emit(
                "subtitle-updated",
                SubtitlePayload {
                    ocr: ocr_text,
                    translated: cached.clone(),
                },
            );
            continue;
        }

        let cfg = state.config.lock().unwrap().clone();
        let combined_glossary = build_combined_glossary(&cfg.characters, &cfg.glossary);
        let translation_result = if cfg.provider == "ollama" {
            translate_ollama(
                &client,
                &cfg.local_url,
                &cfg.local_model,
                &cfg.category,
                &cfg.source_lang,
                &cfg.game_tone,
                &combined_glossary,
                &context,
                &ocr_text,
            )
            .await
        } else if cfg.api_key.trim().is_empty() {
            let _ = app.emit(
                "subtitle-updated",
                SubtitlePayload {
                    ocr: ocr_text,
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
                &cfg.source_lang,
                &cfg.game_tone,
                &combined_glossary,
                &context,
                &ocr_text,
            )
            .await
        };

        match translation_result {
            Ok(translated) if !translated.is_empty() => {
                cache.put(ocr_text.clone(), translated.clone());
                if context.len() >= MAX_CONTEXT_LINES {
                    context.pop_front();
                }
                context.push_back((ocr_text.clone(), translated.clone()));

                let _ = app.emit(
                    "subtitle-updated",
                    SubtitlePayload {
                        ocr: ocr_text,
                        translated,
                    },
                );
            }
            Ok(_) => {}
            Err(err) => {
                eprintln!("Translation error: {err}");
            }
        }
    }
}

fn build_combined_glossary(
    characters: &[crate::state::CharacterProfile],
    extra_glossary: &str,
) -> String {
    let mut lines: Vec<String> = characters
        .iter()
        .filter(|c| !c.source_name.trim().is_empty() || !c.thai_name.trim().is_empty())
        .map(|c| {
            let rel = if c.relation.trim().is_empty() {
                String::new()
            } else {
                format!(" ({})", c.relation.trim())
            };
            format!("- {} => {}{}", c.source_name.trim(), c.thai_name.trim(), rel)
        })
        .collect();

    if !extra_glossary.trim().is_empty() {
        lines.push(extra_glossary.trim().to_string());
    }
    lines.join("\n")
}

fn build_prompt(
    category: &str,
    source_lang: &str,
    game_tone: &str,
    glossary: &str,
    context: &VecDeque<(String, String)>,
    text: &str,
) -> String {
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

    let category_rules = match category {
        "general" => {
            "You are a real-time video game subtitle translator translating from {lang} to natural, concise Thai.\n\
             Rules:\n\
             - Output ONLY the Thai translation. No explanations, no quotes, no markdown.\n\
             - Keep it punchy and easy to read quickly during gameplay.\n\
             - Use natural Thai gaming terms; no need to force kinship pronouns unless obvious."
        }
        "vn" => {
            "You are a real-time Visual Novel subtitle translator translating from {lang} to natural Thai.\n\
             Rules:\n\
             - Output ONLY the Thai translation. No explanations, no quotes, no markdown.\n\
             - Preserve speaker name if present (e.g. 'Alice: ...').\n\
             - Keep character pronouns, emotion, and tone consistent with the Glossary and context."
        }
        _ => {
            "You are a real-time Visual Novel / adult game subtitle translator translating from {lang} to natural, uncensored Thai.\n\
             Rules:\n\
             - Output ONLY the Thai translation. No explanations, no quotes, no markdown.\n\
             - Preserve speaker name if present (e.g. 'Maria: ...').\n\
             - STRICTLY follow Thai kinship/relationship pronouns from the Glossary and context (e.g. ป้า/หลาน, พี่/น้อง, ฉัน/นาย, หนู/พี่) instead of robotic 'ฉัน/คุณ'.\n\
             - Keep emotion, intimacy, and tone natural."
        }
    }
    .replace("{lang}", source_lang);

    format!(
        "{category_rules}\n\
         Game Genre/Tone: {game_tone}\n\
         Glossary:\n{glossary_block}\n\n\
         Recent Context:\n{context_block}\n\n\
         Current Subtitle:\n{text}"
    )
}

#[allow(clippy::too_many_arguments)]
async fn translate_ollama(
    client: &Client,
    local_url: &str,
    model: &str,
    category: &str,
    source_lang: &str,
    game_tone: &str,
    glossary: &str,
    context: &VecDeque<(String, String)>,
    text: &str,
) -> Result<String, String> {
    let prompt = build_prompt(category, source_lang, game_tone, glossary, context, text);
    let body = json!({
        "model": model,
        "stream": false,
        "keep_alive": "10m",
        "messages": [
            { "role": "user", "content": prompt }
        ],
        "options": {
            "num_ctx": 1024,
            "temperature": 0.3,
            "num_predict": 256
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

    Ok(translated)
}

#[allow(clippy::too_many_arguments)]
async fn translate_gemini(
    client: &Client,
    api_key: &str,
    model: &str,
    category: &str,
    source_lang: &str,
    game_tone: &str,
    glossary: &str,
    context: &VecDeque<(String, String)>,
    text: &str,
) -> Result<String, String> {
    let url = format!(
        "https://generativelanguage.googleapis.com/v1beta/models/{model}:generateContent?key={api_key}"
    );

    let prompt = build_prompt(category, source_lang, game_tone, glossary, context, text);

    let body = json!({
        "contents": [{
            "parts": [{ "text": prompt }]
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
