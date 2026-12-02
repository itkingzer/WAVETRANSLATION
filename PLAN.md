# Implementation Plan: AutoSubScreen Realtime

แผนการพัฒนาระบบแปลซับเกมเรียลไทม์ด้วย **Rust + Tauri v2 + Windows OCR + Fast LLM** แบ่งเป็น 4 เฟส เพื่อให้ทดสอบกับเกมจริงได้เร็วและต่อยอดได้เป็นระบบ

---

## Phase 1: MVP — Core Pipeline (จับภาพ → อ่าน → แปล → ขึ้นจอ)

**เป้าหมาย:** เปิดเกม Borderless, ลากกรอบเลือกซับ, แล้วเห็นซับไทยขึ้นทับหน้าจอได้จริง

- [ ] **1.1 เตรียมสภาพแวดล้อม & โครงสร้าง Tauri v2**
  - ตรวจสอบ `rustc`, `cargo`, `node`, และ WebView2
  - สร้างโปรเจกต์ Tauri v2 (`src-tauri` + Frontend HTML/CSS/TS แบบเบา ไม่มี Framework หนัก)
- [ ] **1.2 หน้าต่าง Overlay & ROI Selector**
  - สร้างหน้าต่าง **Overlay** แบบ `transparent: true`, `decorations: false`, `alwaysOnTop: true`, `skipTaskbar: true`, และ `set_ignore_cursor_events(true)`
  - สร้างหน้าต่าง **ROI Selector** แบบเต็มจอโปร่งแสง ให้ผู้ใช้ลากเมาส์เลือกพิกัด `(x, y, width, height)` ของแถบซับไตเติล
- [ ] **1.3 Capture + Pixel Diff + Debounce (`capture.rs`)**
  - ใช้ `windows-capture` จับภาพที่ ~10 FPS แล้ว Crop เฉพาะกรอบ ROI
  - คำนวณ Mean Absolute Difference (MAD) เทียบกับเฟรมก่อนหน้า
  - ใส่ **Stability Check (Debounce ~120 ms)**: รอให้ภาพนิ่งก่อนส่งต่อ เพื่อกันการแปลระหว่างตัวอักษรกำลัง fade-in
- [ ] **1.4 Windows OCR (`ocr.rs`)**
  - เรียก `Windows::Media::Ocr::OcrEngine` ผ่าน `windows` crate
  - รองรับการเลือกภาษาต้นทาง (เช่น `en-US`, `ja`, `zh-Hans`)
- [ ] **1.5 Translator พื้นฐาน (`translator.rs`)**
  - เชื่อมต่อ Fast LLM (Gemini Flash API) ด้วย `reqwest` + `tokio`
  - ส่งข้อความจาก OCR ไปแปลเป็นไทย และ Emit event `subtitle-updated` ไปยัง Overlay

**เกณฑ์ผ่าน Phase 1:** ซับภาษาไทยขึ้นทับหน้าจอเกมได้ภายใน < 1 วินาทีหลังซับเกมเปลี่ยน และคลิกเมาส์ทะลุ Overlay ไปเล่นเกมได้ปกติ

---

## Phase 2: ความแม่นยำ, บริบทเกม และ Cache

**เป้าหมาย:** แปลเป็นธรรมชาติ เข้ากับน้ำเสียงตัวละคร ไม่แปลซ้ำซ้อน และอ่านฟอนต์เกมยากๆ ได้ดีขึ้น

- [ ] **2.1 Smart Cache & Fuzzy Deduplication**
  - เก็บ `LruCache` ของ `(source_text -> translated_thai)`
  - ใช้ `strsim::normalized_levenshtein` เช็กความคล้ายกับประโยคก่อนหน้า (ถ้าคล้าย > 90% ให้ข้าม ลดการแปลซ้ำจาก noise ของ OCR)
- [ ] **2.2 Sliding Context Buffer**
  - เก็บประวัติบทสนทนา 3–5 ประโยคล่าสุด (`VecDeque<(String, String)>`) แนบใน Prompt เพื่อให้สรรพนามและการต่อเนื่องของประโยคเป็นธรรมชาติ
- [ ] **2.3 Game Glossary & Persona Config**
  - รองรับไฟล์ `glossary.json` (ชื่อตัวละคร, ชื่อสกิล, สถานที่, โทนภาษาของเกม เช่น Fantasy RPG / Sci-Fi / Visual Novel)
- [ ] **2.4 Image Pre-processing**
  - เพิ่มตัวเลือก Upscale 2x, Grayscale, และ Thresholding (กรองเฉพาะสีตัวอักษรซับ) ก่อนส่งเข้า `OcrEngine`
- [ ] **2.5 Vision Fallback Mode (Optional)**
  - กรณีฟอนต์เกมประหลาดจน Windows OCR อ่านไม่ได้ ให้ส่งภาพ Crop ตรงไปให้ Multimodal LLM อ่านและแปลในคำสั่งเดียว

**เกณฑ์ผ่าน Phase 2:** ชื่อตัวละครไม่ถูกแปลเพี้ยน, สรรพนามต่อเนื่อง, และประโยคซ้ำขึ้นทันทีใน 0 ms

---

## Phase 3: ประสบการณ์ใช้งานจริง (UX, Hotkeys & Profiles)

**เป้าหมาย:** ควบคุมทุกอย่างได้จากในเกมโดยไม่ต้อง Alt-Tab

- [ ] **3.1 Global Hotkeys (`hotkeys.rs`)**
  - `F8`: เปิด/ปิดการแปลอัตโนมัติ (Pause/Resume)
  - `F9`: เปิด ROI Selector เพื่อลากกรอบซับใหม่
  - `F10`: Manual Trigger — บังคับจับภาพและแปลทันที 1 ครั้ง
  - `F11`: ซ่อน/แสดง Overlay ชั่วคราว
- [ ] **3.2 Overlay Customization**
  - ปรับขนาดฟอนต์, สีตัวอักษร, สีขอบ/เงา, ความทึบพื้นหลังกล่องซับ และลากย้ายตำแหน่งกล่องซับได้ (เมื่อเข้าโหมด Unlock)
- [ ] **3.3 Game Profiles**
  - บันทึก/โหลดการตั้งค่า (พิกัด ROI, ภาษาต้นทาง, Glossary, Pre-processing) แยกตามชื่อเกม

**เกณฑ์ผ่าน Phase 3:** ผู้ใช้เปิดโปรแกรม เลือกโปรไฟล์เกม แล้วเล่นได้ยาวโดยไม่ต้องสลับหน้าต่าง

---

## Phase 4: โหมดออฟไลน์และแพ็กเกจ (Production)

**เป้าหมาย:** รองรับการใช้งานแบบไม่เสียค่า API และพร้อมแจกจ่าย

- [ ] **4.1 Local LLM Provider**
  - เพิ่ม Adapter สำหรับ Ollama / LM Studio (`http://localhost:11434` หรือ OpenAI-compatible endpoint)
- [ ] **4.2 Packaging & Release**
  - Build release binary ด้วย `cargo tauri build`
  - ทำ System Tray icon พร้อมเมนูเปิดหน้าตั้งค่า / เลือกโปรไฟล์ / ออกจากโปรแกรม
