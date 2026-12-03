use windows::core::HSTRING;
use windows::Globalization::Language;
use windows::Graphics::Imaging::{BitmapAlphaMode, BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::DataWriter;

/// Runs Windows built-in WinRT OCR on a cropped RGBA8 buffer, preserving line breaks.
pub fn recognize_rgba(
    rgba: &[u8],
    width: u32,
    height: u32,
    lang_tag: &str,
) -> Result<String, String> {
    if width == 0 || height == 0 || rgba.len() < (width * height * 4) as usize {
        return Ok(String::new());
    }

    let language = Language::CreateLanguage(&HSTRING::from(lang_tag))
        .map_err(|e| format!("Invalid OCR language '{lang_tag}': {e}"))?;

    let engine = OcrEngine::TryCreateFromLanguage(&language)
        .map_err(|e| format!("Windows OCR unavailable for '{lang_tag}': {e}"))?;

    let writer = DataWriter::new().map_err(|e| format!("DataWriter error: {e}"))?;
    writer
        .WriteBytes(rgba)
        .map_err(|e| format!("WriteBytes error: {e}"))?;
    let buffer = writer
        .DetachBuffer()
        .map_err(|e| format!("DetachBuffer error: {e}"))?;

    let bitmap = SoftwareBitmap::CreateCopyWithAlphaFromBuffer(
        &buffer,
        BitmapPixelFormat::Rgba8,
        width as i32,
        height as i32,
        BitmapAlphaMode::Premultiplied,
    )
    .map_err(|e| format!("SoftwareBitmap error: {e}"))?;

    let result = engine
        .RecognizeAsync(&bitmap)
        .map_err(|e| format!("RecognizeAsync start error: {e}"))?
        .get()
        .map_err(|e| format!("RecognizeAsync wait error: {e}"))?;

    if let Ok(lines) = result.Lines() {
        let mut out_lines = Vec::new();
        if let Ok(count) = lines.Size() {
            for i in 0..count {
                if let Ok(line) = lines.GetAt(i) {
                    if let Ok(txt) = line.Text() {
                        let cleaned = normalize_line(&txt.to_string());
                        if !cleaned.is_empty() {
                            out_lines.push(cleaned);
                        }
                    }
                }
            }
        }
        if !out_lines.is_empty() {
            return Ok(out_lines.join("\n"));
        }
    }

    let text = result
        .Text()
        .map_err(|e| format!("OcrResult text error: {e}"))?
        .to_string();

    Ok(normalize_line(&text))
}

fn normalize_line(input: &str) -> String {
    input.split_whitespace().collect::<Vec<_>>().join(" ")
}
