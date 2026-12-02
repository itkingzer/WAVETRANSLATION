# System Architecture: AutoSubScreen Realtime

เอกสารนี้อธิบายโครงสร้างการทำงานภายใน, Data Pipeline, การจัดการ Thread/Async และข้อกำหนดด้าน Performance ของโปรเจกต์

---

## 1. Real-time Data Pipeline

```text
[Game Window (Borderless)]
         │ (10 FPS via windows-capture)
         ▼
[Crop to ROI (x, y, w, h)]
         │
         ▼
[Pixel Diff & Stability Check] ──(ยังไม่เปลี่ยน / กำลัง fade)──▶ Drop Frame
         │ (นิ่ง > 120 ms)
         ▼
[Pre-processing (Optional: 2x Scale / Threshold)]
         │
         ▼
[Windows::Media::Ocr::OcrEngine] ──(ข้อความว่าง)──▶ Drop
         │
         ▼
[Fuzzy Match + LRU Cache] ──(ซ้ำ / คล้ายเดิม > 90%)──▶ ใช้คำแปลเดิม (0 ms)
         │ (ข้อความใหม่)
         ▼
[LLM Translator (tokio async)]
  ├── System Prompt (Game Persona + Strict Short Thai Output)
  ├── Glossary (ชื่อตัวละคร / ศัพท์เฉพาะ)
  └── Sliding Context (3–5 ประโยคล่าสุด)
         │
         ▼
[Tauri Event: "subtitle-updated"] ──▶ [Transparent Click-Through Overlay]
```

---

## 2. Threading & Concurrency Model

เพื่อให้ UI ลื่นและไม่บล็อกเฟรมเรตเกม งานทั้งหมดถูกแยกออกเป็น 3 ส่วน:

1. **Main / Tauri UI Thread:**
   - จัดการหน้าต่าง Overlay, ROI Selector, Settings และ System Tray
   - รับคำสั่งจากผู้ใช้ผ่าน Tauri Commands (`set_roi`, `toggle_pause`, `update_config`)
   - ฟัง Event `subtitle-updated` เพื่ออัปเดต DOM บน Overlay
2. **Capture & OCR Worker (`std::thread`):**
   - `windows-capture` ส่งเฟรมเข้ามาใน callback
   - ทำ Crop, Pixel Diff และส่งเข้า WinRT `OcrEngine` (ทำงานเร็วมากบน CPU ใช้เวลา ~20–50 ms)
   - เมื่อได้ข้อความใหม่ที่ไม่ซ้ำ Cache จึงส่งผ่าน `tokio::sync::mpsc::channel` (ใช้ `try_send` เพื่อไม่ให้คิวค้างถ้า API ช้า)
3. **Async Translation Task (`tokio::spawn`):**
   - รอรับข้อความจาก `mpsc::Receiver`
   - ยิง HTTP POST ไปยัง LLM API (หรือ Local Ollama)
   - บันทึกลง Cache + Context Buffer แล้ว `app_handle.emit("subtitle-updated", payload)`

---

## 3. Window Architecture (Tauri v2)

| Window Label | หน้าที่ | คุณสมบัติสำคัญ |
| :--- | :--- | :--- |
| `overlay` | แสดงซับภาษาไทยทับเกม | `transparent: true`, `decorations: false`, `alwaysOnTop: true`, `skipTaskbar: true`, `set_ignore_cursor_events(true)` |
| `roi-selector` | ลากกรอบเลือกโซนซับ | Fullscreen, `transparent: true`, `alwaysOnTop: true`, ปิดตัวเองทันทีหลังปล่อยเมาส์ |
| `settings` | ตั้งค่า API, ภาษา, ฟอนต์, Glossary | หน้าต่างปกติ แสดงเมื่อกด System Tray หรือ Hotkey |

---

## 4. Prompt Design สำหรับแปลเกม (Low-Latency + Context)

เป้าหมายคือ **สั้น, เร็ว, ไม่มีคำอธิบายส่วนเกิน, และรักษาโทนภาษาเกม**:

```text
System:
You are a real-time video game subtitle translator translating from {source_lang} to natural Thai.
Game Genre/Tone: {game_tone}
Glossary (keep these exact Thai/transliterated names):
{glossary_entries}

Rules:
- Output ONLY the Thai translation. No explanations, no quotes, no markdown.
- Keep pronouns and tone consistent with the recent context.
- Keep it concise so the player can read it quickly on screen.

Recent Context:
{last_3_to_5_lines}

Current Subtitle:
{ocr_text}
```

---

## 5. Performance & Resource Targets

- **RAM Usage (Idle / Running):** < 80 MB
- **CPU Usage (Capture + Diff):** < 2–3%
- **End-to-End Latency:**
  - Cache Hit: **< 5 ms**
  - OCR + Fast LLM API: **400 – 800 ms**
