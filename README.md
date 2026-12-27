# File Wheel

โปรแกรมสำหรับ Windows ที่ช่วยให้แปลงไฟล์รูปภาพได้ทันทีเพียง **กดคลิกขวาค้าง (~250ms)** บนไฟล์รูปภาพใน File Explorer หรือ Desktop แล้วลากเมาส์เลือกนามสกุลจากวงล้อที่เด้งขึ้นมา

## ฟีเจอร์หลัก (v1)
- **Right-Click Hold Radial Wheel:** คลิกขวาค้างบนไฟล์รูปภาพ → ลากเลือกนามสกุล → ปล่อยเมาส์เพื่อแปลงไฟล์ทันที (ปล่อยตรงกลางหรือกด `Esc` เพื่อยกเลิก)
- **รองรับไฟล์รูปภาพ:** `PNG`, `JPG`, `WEBP`, `PDF`, `ICO`, `BMP` โดยซ่อนนามสกุลเดียวกับไฟล์ต้นฉบับอัตโนมัติ และรองรับการแปลงทีละหลายไฟล์ (Batch)
- **บันทึกไฟล์ปลอดภัย:** บันทึกไว้โฟลเดอร์เดียวกับไฟล์เดิม ไม่ลบไฟล์ต้นฉบับ และเติมเลข `_1`, `_2`, ... อัตโนมัติเมื่อชื่อซ้ำ
- **Modern Dark Glass UI:** วงล้อกระจกฝ้าโปร่งแสงพร้อมแอนิเมชันลื่นไหล และ Toast แจ้งสถานะหลังแปลงเสร็จ
- **System Tray Background:** ทำงานเงียบ ๆ ใน System Tray และตรวจจับเฉพาะไฟล์รูปภาพใน File Explorer / Desktop

## โครงสร้าง Cargo Workspace
โปรเจกต์แบ่งออกเป็น 3 crates ใต้โฟลเดอร์ `crates/`:
- `fw-converter` — Pure Rust library สำหรับแปลงไฟล์รูปภาพ (สามารถนำไปใช้ต่อกับ CLI หรือแอปอื่นได้)
- `fw-win32` — Windows API (`WH_MOUSE_LL` Mouse Hook + File Explorer / Desktop Shell Selection)
- `fw-app` — Tauri v2 Desktop App (Overlay Wheel UI, Toast, System Tray)

## คำสั่งพื้นฐาน
```powershell
# ตรวจสอบและรันเทสต์ทั้ง workspace
cargo test --workspace

# รันแอปหลัก
cargo run -p fw-app
```

## เอกสารที่เกี่ยวข้อง
- โครงสร้างโปรเจกต์: [`PROJECT_STRUCTURE.md`](./PROJECT_STRUCTURE.md)
- ประวัติเวอร์ชัน: [`CHANGELOG.md`](./CHANGELOG.md)
"# file-wheel" 
