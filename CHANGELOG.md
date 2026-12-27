# Changelog

บันทึกประวัติการเปลี่ยนแปลงทั้งหมดของโปรเจกต์ **File Wheel** (วงล้อแปลงไฟล์รูปภาพสำหรับ Windows)

รูปแบบเอกสารนี้อ้างอิงตาม [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) และใช้ระบบหมายเลขเวอร์ชันแบบ [Semantic Versioning](https://semver.org/spec/v2.0.0.html)

## [Unreleased]

### Changed
- ปรับโครงสร้างโปรเจกต์เป็น **Rust Cargo Workspace (Multi-Crate)** แยกออกเป็น 3 crates ใต้ `crates/`:
  - `crates/fw-converter` (Pure Rust core สำหรับแปลงรูปภาพ + Integration tests)
  - `crates/fw-win32` (Win32 Mouse Hook `WH_MOUSE_LL` + Explorer/Desktop Shell)
  - `crates/fw-app` (Tauri v2 Desktop App, System Tray และ `ui/` WebView)

### Added
- สร้างไฟล์ `Cargo.toml` ระดับ Workspace และ Manifest ของทั้ง 3 crates พร้อมโมดูลเริ่มต้น
- เพิ่มลอจิก `ImageFormat` (ซ่อนนามสกุลต้นฉบับอัตโนมัติ), `unique_output_path` (เติม `_1`, `_2` เมื่อชื่อซ้ำ) และ Integration tests ใน `crates/fw-converter/tests/converter_tests.rs`

### Planned
- เชื่อม `image` crate และ PDF writer เข้ากับ `fw-converter`
- พัฒนา Win32 `WH_MOUSE_LL` hook และ Shell COM / UIA ใน `fw-win32`
- ติดตั้ง Tauri v2, System Tray และสร้างวงล้อ Modern Dark Glass UI + Toast ใน `fw-app`

## [0.1.0] - 2026-12-27

### Added
- สร้างโฟลเดอร์โปรเจกต์ `D:\project-ai\file-wheel` และวางโครงสร้างโฟลเดอร์เริ่มต้น
- สร้างเอกสารโครงสร้างโปรเจกต์ `PROJECT_STRUCTURE.md`
- สร้างไฟล์บันทึกเวอร์ชัน `CHANGELOG.md`
- สร้างไฟล์ภาพรวมโปรเจกต์ `README.md` และ `.gitignore`
- สร้างกฎสำหรับ AI Agent ที่ `.agents/rules/project-maintenance.md` เพื่อบังคับอัปเดต `CHANGELOG.md` ทุกครั้งที่อัปเดตเวอร์ชัน และอัปเดต `PROJECT_STRUCTURE.md` ทุกครั้งที่มีการเปลี่ยนแปลงไฟล์หรือโครงสร้าง
