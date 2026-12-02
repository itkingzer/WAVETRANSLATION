<div align="center">

<img src="docs/assets/banner.jpg" alt="WaveTranslate Banner" width="760" />

<h3>โปรแกรมแปลซับไตเติลเกมแบบเรียลไทม์เป็นภาษาไทยสำหรับ Windows</h3>
<p>เบาเครื่อง • เร็ว • รองรับ Local LLM (Ollama) ออฟไลน์ 100% • ธีม Liquid Glass ใช้ง่ายใน 2 คลิก</p>

<p>
  <a href="https://github.com/itkingzer/WAVETRANSLATION/releases">
    <img src="https://img.shields.io/github/v/release/itkingzer/WAVETRANSLATION?style=for-the-badge&color=0666e0&label=Download%20.EXE" alt="Download Release" />
  </a>
  <img src="https://img.shields.io/badge/Platform-Windows%2010%2F11-18a8ff?style=for-the-badge&logo=windows" alt="Windows" />
  <img src="https://img.shields.io/badge/Built%20with-Rust%20%2B%20Tauri%20v2-12d69a?style=for-the-badge&logo=rust" alt="Rust + Tauri v2" />
</p>

</div>

---

## ✨ จุดเด่น (Features)

* ⚡ **Native Speed & Low Overhead:** จับภาพหน้าจอด้วย `windows-capture` (DirectX) และอ่านข้อความด้วย `Windows::Media::Ocr` ของระบบโดยตรง ไม่แย่งเฟรมเรตเกม
* 🤖 **Local LLM (Ollama) & Gemini API:** รันออฟไลน์ฟรีบนเครื่องได้ 100% (ดึงรายชื่อโมเดลในเครื่องให้อัตโนมัติ) เหมาะกับทั้งเกมทั่วไปและ Visual Novel / Ren'Py
* 🎮 **Game Profiles & Categories:** บันทึกพิกัดกรอบซับ + ตัวละครแยกตามแต่ละเกม พร้อมหมวดหมู่ปรับโทนอัตโนมัติ:
  * **เกมทั่วไป (Action / RPG / FPS):** แปลกระชับ อ่านไว
  * **Visual Novel / เกมเนื้อเรื่อง:** เน้นอารมณ์ตัวละครและสำนวนนิยาย
  * **เกมผู้ใหญ่ 18+ / Ren'Py:** แปลตรงไปตรงมา ไม่เซ็นเซอร์ พร้อมระบบสรรพนามความสัมพันธ์
* 🎭 **Character Relationship & Color Tags:** กำหนดชื่อไทย, ความสัมพันธ์ (`ป้า/หลาน`, `พี่/น้อง`, `ฉัน/แก`), และสีชื่อประจำตัวของแต่ละตัวละคร
* 🪟 **Liquid Glass UI & Click-Through Overlay:**
  * หน้าหลักใช้ง่ายใน 2 ขั้นตอน (*1. ครอบกรอบซับ → 2. เริ่มแปลเลย!*)
  * ลากย้ายกล่องซับไปวางตรงไหนของจอก็ได้ ปรับขนาด, สีข้อความ, สีขอบ, ความหนาขอบ, และความทึบพื้นหลังได้อิสระ
  * โหมดเล่นเกมคลิกเมาส์ทะลุ Overlay ได้ 100% ไม่บังปุ่มในเกม
* 🚀 **GitHub Update Checker:** เช็กเวอร์ชันใหม่และแสดงรายละเอียดสิ่งที่อัปเดตจาก GitHub Releases ให้อัตโนมัติ

---

## 🚀 วิธีใช้งาน (Quick Start)

### สำหรับผู้ใช้งานทั่วไป (ไม่ต้องติดตั้งโปรแกรมเสริม)
1. ดาวน์โหลดไฟล์ติดตั้ง `.exe` ล่าสุดจากหน้า [**Releases**](https://github.com/itkingzer/WAVETRANSLATION/releases)
2. หากใช้โหมดออฟไลน์ ให้ติดตั้ง [**Ollama**](https://ollama.com/) แล้วโหลดโมเดลที่แนะนำ (สำหรับ VRAM 8 GB):
   ```powershell
   ollama pull gemma3:4b
   # หรือสำหรับ Visual Novel / Uncensored:
   ollama pull huihui_ai/qwen2.5-abliterate:7b
   ```
3. เปิดเกมในโหมด **Borderless Windowed** หรือ **Windowed** *(โหมด Exclusive Fullscreen จะบัง Overlay ของ Windows)*
4. เปิด **WaveTranslate** → กด **ครอบกรอบซับในเกม** → กด **เริ่มแปลซับเลย!**

---

## 🛠️ สำหรับนักพัฒนา (Development)

```powershell
# ติดตั้ง dependencies และเปิดโหมดพัฒนา
npm install
npm run dev

# Build ตัวติดตั้ง .exe (NSIS)
npm run build
```

### Tech Stack
| ส่วนประกอบ | เทคโนโลยี |
| :--- | :--- |
| **Desktop Framework** | Tauri v2 (Rust + HTML/CSS/JS) |
| **Screen Capture** | `windows-capture` (Windows Graphics Capture API) |
| **OCR Engine** | `Windows::Media::Ocr` (WinRT Built-in) |
| **Translation** | `tokio` + `reqwest` (Ollama Local API / Gemini API) |
| **Deduplication** | `lru` Cache + `strsim` Normalized Levenshtein |

---

## 📚 เอกสารเพิ่มเติม

* 📋 [PLAN.md](./PLAN.md) — แผนการพัฒนาและ Roadmap
* 🏗️ [ARCHITECTURE.md](./ARCHITECTURE.md) — สถาปัตยกรรม Data Pipeline และ Threading Model
* 🎨 [UXUI_PROMAX.md](./UXUI_PROMAX.md) — แนวทางการออกแบบ UX/UI

---

<div align="center">
  <img src="docs/assets/logo.jpg" alt="WaveTranslate Logo" width="140" />
  <br />
  <sub>WaveTranslate — Real-Time Game Subtitle Translation for Windows</sub>
</div>
