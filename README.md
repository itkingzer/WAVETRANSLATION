# AutoSubScreen Realtime (Rust + Tauri v2)

ระบบแปลซับไตเติลเกมแบบเรียลไทม์เป็นภาษาไทย สำหรับ Windows ที่ออกแบบให้ **เบาเครื่อง, เร็ว (Latency ต่ำ), ฟอนต์ไทยสวย, และแปลเข้ากับบริบทเกม**

---

## จุดเด่นของสถาปัตยกรรม

- **Native Speed & Low Overhead:** Core จับภาพและ OCR เขียนด้วย **Rust** กินทรัพยากรน้อย ไม่แย่งเฟรมเรตเกม
- **Built-in Windows OCR:** ใช้ `Windows::Media::Ocr` (WinRT) ผ่าน `windows` crate — ฟรี ออฟไลน์ เร็ว (~20–50 ms) ไม่ต้องพ่วงโมเดล OCR ขนาดใหญ่
- **Context-Aware Translation:** ใช้ Fast LLM (เช่น Gemini Flash หรือ Local LLM ผ่าน Ollama) พร้อม **Sliding Context (3–5 ประโยคล่าสุด)** และ **Game Glossary** ทำให้สรรพนาม (ข้า/เจ้า, ฉัน/นาย, ผม/คุณ) และชื่อตัวละครถูกต้องต่อเนื่อง
- **Crisp Thai Overlay:** ใช้ **Tauri v2** สร้างหน้าต่าง Overlay โปร่งใส คลิกทะลุได้ (`Click-through`) แสดงสระ/วรรณยุกต์ภาษาไทยได้สมบูรณ์พร้อมขอบและเงาอ่านง่าย

---

## Tech Stack

| ส่วนประกอบ | เทคโนโลยี / Crate | หน้าที่ |
| :--- | :--- | :--- |
| **App Framework & UI** | `Tauri v2` (Rust + HTML/CSS/TS) | หน้าต่าง Overlay คลิกทะลุ, ROI Selector, หน้าตั้งค่า |
| **Screen Capture** | `windows-capture` | จับภาพหน้าจอด้วย Windows Graphics Capture API |
| **OCR Engine** | `windows` (`Windows::Media::Ocr`) | อ่านข้อความจากภาพบน Windows 10/11 |
| **Image Processing** | `image` | Crop พื้นที่ซับ (ROI), แปลง Pixel Diff, ขยาย/ปรับคอนทราสต์ |
| **Async & HTTP** | `tokio`, `reqwest`, `serde_json` | ยิง API แปลภาษาแบบ Non-blocking |
| **Global Hotkeys** | `global-hotkey` | คีย์ลัดเปิด/ปิดซับ, เลือกกรอบใหม่ ระหว่างเล่นเกม |
| **Fuzzy Cache** | `strsim` | เทียบความคล้ายข้อความ กัน OCR อ่านเพี้ยนเล็กน้อยแล้วแปลซ้ำ |

---

## โครงสร้างโปรเจกต์ (เป้าหมาย)

```text
AutoSubScreeb_Realtime/
├── README.md
├── PLAN.md                      # แผนการพัฒนา 4 เฟส
├── ARCHITECTURE.md              # รายละเอียด Pipeline, Threading และ IPC
├── AGENTS.md                    # กฎและแนวทางสำหรับ AI Agent ในโปรเจกต์นี้
├── .agents/
│   └── skills/
│       └── game-sub-translator/
│           └── SKILL.md         # Skill คู่มือการพัฒนาและดีบักโปรเจกต์
└── src-tauri/                   # (Phase 1) Rust Backend + Tauri Config
    ├── Cargo.toml
    └── src/
        ├── main.rs
        ├── capture.rs           # Screen capture + ROI + Pixel Diff
        ├── ocr.rs               # Windows.Media.Ocr wrapper
        ├── translator.rs        # LLM client + Prompt + Context + Glossary + Cache
        └── hotkeys.rs           # Global hotkeys
```

---

## ข้อกำหนดเบื้องต้นในการใช้งานกับเกม

- ตั้งค่าการแสดงผลของเกมเป็น **Borderless Windowed** หรือ **Windowed** (โหมด Exclusive Fullscreen ของเกมจะไม่ยอมให้หน้าต่าง Overlay ใดๆ แสดงทับ)
- ติดตั้ง Windows Language Pack ของภาษาต้นทางเกม (เช่น English, Japanese, Chinese) เพื่อให้ `Windows::Media::Ocr` อ่านภาษานั้นๆ ได้

---

## เอกสารที่เกี่ยวข้อง

- ดูแผนการพัฒนาแบบละเอียดได้ที่ [PLAN.md](./PLAN.md)
- ดูรายละเอียด Pipeline และสถาปัตยกรรมได้ที่ [ARCHITECTURE.md](./ARCHITECTURE.md)
