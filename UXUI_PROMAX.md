# UX/UI Pro Max Specification — AutoSubScreen Realtime

เอกสารนี้กำหนดมาตรฐานการออกแบบ UX/UI ของ `AutoSubScreen Realtime` ภายใต้แนวคิด **"5-Year-Old Friendly & Zero-Friction Modal Flow"** — ใช้ง่ายที่สุดใน 3 คลิก, ไม่มีหน้าจอรกลูกตา, และใช้ Modal Popup ที่ลื่นไหล

---

## 1. Core Design Principles

1. **หน้าหลักต้องโล่ง (3-Action Hub):**
   - ผู้ใช้ทั่วไป (หรือเด็ก 5 ขวบ) ต้องเห็นแค่ **3 อย่างหลัก** บนหน้าแรก:
     1. **ปุ่มขั้นที่ 1:** เลือกกรอบซับในเกม (พร้อมสถานะ `✅ เลือกแล้ว` / `⏳ ยังไม่เลือก`)
     2. **ปุ่มขั้นที่ 2 (Hero CTA):** ปุ่มใหญ่ที่สุด **"▶ เริ่มแปลซับเลย!"** / **"⏸ หยุดแปล"**
     3. **ปุ่มเสริม:** `👁 ลองโชว์ซับบนจอ`, `⚙ ตั้งค่า`, และ `? วิธีใช้`
2. **ซ่อนความซับซ้อนไว้ใน Smooth Modal Popups:**
   - การตั้งค่าโมเดล AI, API Key, Ollama URL, หน่วงเวลาพิมพ์ (ms), และ Glossary ทั้งหมดอยู่ใน **Settings Modal**
   - คู่มือการใช้งานแบบ 3 ขั้นตอนอยู่ใน **Guide Modal**
   - เปิด/ปิด Modal ด้วย Animation แบบ Spring (`cubic-bezier(0.16, 1, 0.3, 1)`) + Backdrop Blur นุ่มนวล และปิดได้ด้วยปุ่ม `Esc` หรือคลิกพื้นหลัง
3. **Feedback ทันใจ (Instant Visual Feedback):**
   - ทุกการกดปุ่มต้องมี Micro-interaction (กดแล้วยุบเล็กน้อย, เปลี่ยนสีชัดเจน, หรือมี **Toast Popup** เด้งแจ้งเตือน)
   - ไม่ใช้ศัพท์เทคนิคยากๆ บนปุ่มหลัก (เช่น ใช้ *"ครอบกรอบซับ"* แทน *"Set ROI"*, ใช้ *"หน่วงรอข้อความนิ่ง"* พร้อมปุ่มเลือกเร็ว *"ไว / Ren'Py พอดี / ช้า"*)

---

## 2. Motion & Modal Tokens

- **Backdrop:** `rgba(7, 9, 13, 0.68)` + `backdrop-filter: blur(8px)`
- **Modal Transition:**
  - Open: `opacity: 0 → 1`, `transform: translateY(16px) scale(0.96) → translateY(0) scale(1)`
  - Timing: `260ms cubic-bezier(0.16, 1, 0.3, 1)`
- **Button Press:** `transform: scale(0.97)` on `:active`
- **Toast Popup:** Slide-up fade-in จากขอบล่างกลางจอ แสดง 2.2 วินาทีแล้วจางหาย

---

## 3. Color Semantics

| ความหมาย | สี | การใช้งาน |
| :--- | :--- | :--- |
| **Primary / Action** | `#3b82f6` (Blue) | ปุ่มเลือกกรอบซับ, ปุ่มบันทึก |
| **Running / Success** | `#22c55e` (Green) | สถานะกำลังแปล, ปุ่มเริ่มแปล, ติ๊กถูกเลือกกรอบแล้ว |
| **Pause / Stop** | `#f59e0b` / `#ef4444` | ปุ่มหยุดพักการแปล |
| **Surface / Card** | `#161922` / `#1e222d` | การ์ดและ Modal แบบ Dark Mode ถนอมสายตาเวลาเล่นเกม |
