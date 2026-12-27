# PROJECT STRUCTURE — File Wheel

เอกสารอธิบายโครงสร้างโฟลเดอร์และหน้าที่ของไฟล์ทั้งหมดภายในโปรเจกต์ **File Wheel** โดยจัดวางตามมาตรฐาน **Rust Cargo Workspace (Multi-Crate)**

> **หมายเหตุ:** เอกสารนี้ต้องได้รับการอัปเดตทุกครั้งที่มีการสร้าง แก้ไข เปลี่ยนชื่อ ย้าย หรือลบไฟล์/โครงสร้างโปรเจกต์ (ตามกฎใน `.agents/rules/project-maintenance.md`)

## แผนผังโครงสร้างโปรเจกต์ (Cargo Workspace Layout)

```text
file-wheel/
├── .agents/
│   └── rules/
│       └── project-maintenance.md     # กฎบังคับอัปเดต CHANGELOG.md และ PROJECT_STRUCTURE.md
├── .github/
│   └── workflows/
│       └── release.yml                # GitHub Actions: บิลด์ NSIS .exe, เซ็น .sig, สร้าง latest.json และปล่อย Release
├── .gitignore                         # ยกเว้นไฟล์บิลด์และไฟล์ชั่วคราว (/target/, *.log ฯลฯ)
├── Cargo.lock                         # ล็อกเวอร์ชัน dependencies ของ Cargo Workspace
├── Cargo.toml                         # Cargo Workspace Root (รวม members และ shared dependencies)
├── CHANGELOG.md                       # บันทึกประวัติการเปลี่ยนแปลงตามเวอร์ชัน
├── PROJECT_STRUCTURE.md               # เอกสารโครงสร้างโปรเจกต์ฉบับนี้
├── README.md                          # ภาพรวมโปรเจกต์ คำสั่งรัน และโครงสร้าง Workspace
└── crates/                            # โฟลเดอร์รวม Crates ย่อยทั้งหมดใน Workspace
    ├── fw-converter/                  # Pure Rust library: แปลงไฟล์รูปภาพ (ไม่ผูก Windows/Tauri)
    │   ├── Cargo.toml                 # Manifest ของ crate fw-converter
    │   ├── src/
    │   │   ├── lib.rs                 # Public API (convert_file, convert_batch)
    │   │   ├── error.rs               # ConvertError enum สำหรับการแปลงไฟล์
    │   │   ├── format.rs              # นิยาม ImageFormat และการซ่อนนามสกุลต้นฉบับ
    │   │   ├── naming.rs              # ลอจิกสร้างชื่อไฟล์ปลายทางไม่ซ้ำ (_1, _2, ...)
    │   │   ├── pdf.rs                 # โมดูลแปลงรูปภาพเป็น PDF
    │   │   └── raster.rs              # โมดูลแปลงรูปภาพ Raster (PNG, JPG, WEBP, ICO, BMP)
    │   └── tests/
    │       └── converter_tests.rs     # Integration tests ทดสอบ format และ collision naming
    ├── fw-win32/                      # Windows API library: Mouse Hook & Explorer/Desktop Shell
    │   ├── Cargo.toml                 # Manifest ของ crate fw-win32
    │   └── src/
    │       ├── lib.rs                 # Public API ของ fw-win32
    │       ├── error.rs               # Win32Error enum
    │       ├── hook.rs                # Win32 WH_MOUSE_LL (ตรวจจับคลิกขวาค้าง 250ms & ปล่อยเมาส์)
    │       └── shell.rs               # อ่านพาธไฟล์ที่เลือกใน File Explorer / Desktop (Shell COM / UIA)
    └── fw-app/                        # Tauri v2 Desktop App: Overlay Window, Tray & WebView UI
        ├── build.rs                   # Tauri build script (เรียก tauri_build::build())
        ├── Cargo.toml                 # Manifest ของแอป (เชื่อม fw-converter, fw-win32, tauri v2, updater, process, dialog)
        ├── tauri.conf.json            # ตั้งค่า Tauri v2, NSIS Installer (.exe) และ Auto-Updater (endpoint + pubkey)
        ├── capabilities/
        │   └── default.json           # ไฟล์กำหนดสิทธิ์ (Capabilities) ของหน้าต่าง wheel (core, dialog, process, updater)
        ├── icons/                     # ไอคอนแอปพลิเคชันและ Windows System Tray (.ico, .png, .icns, AppX/iOS/Android)
        ├── src/
        │   ├── main.rs                # Binary entry point (ซ่อน console ใน Release แล้วเรียก fw_app::run())
        │   ├── lib.rs                 # App entrypoint และลงทะเบียน plugins (dialog, process, updater) + tray
        │   ├── commands.rs            # คำสั่งประมวลผลและ IPC (หาเป้าหมายบนวงล้อ, สั่งแปลงไฟล์)
        │   ├── state.rs               # Shared runtime state (paused, active_files, cursor_pos)
        │   └── tray.rs                # การจัดการเมนูใน Windows System Tray (Pause / Resume / Check for Updates / Quit)
        └── ui/                        # ฝั่งหน้ากากวงล้อ WebView (HTML / CSS / SVG จาก thesvg.org / JS)
            ├── index.html             # หน้าเริ่มต้นของหน้าต่าง Overlay วงล้อ (frontendDist)
            ├── components/            # คอมโพเนนต์วงล้อ (Radial Wheel) และ Toast แจ้งเตือน
            ├── styles/                # สไตล์ชีตธีม Modern Dark Glass และแอนิเมชัน
            └── utils/                 # ฟังก์ชันคำนวณมุมวงล้อและสื่อสารกับ Rust ผ่าน Tauri IPC
```

## ขอบเขตความรับผิดชอบของแต่ละ Crate

| Crate | ชนิด | หน้าที่หลัก | ขึ้นกับ OS / UI |
| :--- | :--- | :--- | :--- |
| `crates/fw-converter` | Library (`lib`) | แปลงไฟล์รูปภาพ (`PNG`, `JPG`, `WEBP`, `PDF`, `ICO`, `BMP`), ตรวจจับนามสกุล, จัดการชื่อไฟล์ซ้ำ `_1`, `_2` | ไม่ (Pure Rust ใช้ซ้ำกับ CLI ได้) |
| `crates/fw-win32` | Library (`lib`) | ดักจับคลิกขวาค้างระดับระบบ (`WH_MOUSE_LL`) และอ่านไฟล์ที่เลือกจาก File Explorer / Desktop | ใช่ (Windows Win32 / COM) |
| `crates/fw-app` | Binary + Library (`bin` + `lib`) | แอปเดสก์ท็อป Tauri v2 รวมวงล้อ Modern Dark Glass Overlay, Toast และ System Tray | ใช่ (Tauri v2 + WebView) |

## เอกสารและไฟล์ระดับ Root

| ไฟล์ / โฟลเดอร์ | หน้าที่ |
| :--- | :--- |
| `.agents/rules/project-maintenance.md` | กฎสำหรับ AI Agent ให้บันทึก `CHANGELOG.md` ทุกครั้งที่เปลี่ยนเวอร์ชัน และอัปเดต `PROJECT_STRUCTURE.md` ทุกครั้งที่โครงสร้างหรือไฟล์เปลี่ยนแปลง |
| `.github/workflows/release.yml` | Workflow บน GitHub Actions ที่ทำงานเมื่อ push tag `v*` เพื่อบิลด์ NSIS `.exe`, เซ็นไฟล์ `.sig`, สร้าง `latest.json` และปล่อย GitHub Release อัตโนมัติ |
| `.gitignore` | กำหนดไฟล์และโฟลเดอร์ที่ยกเว้นจาก Git เช่น `/target/` ของ Cargo |
| `Cargo.toml` / `Cargo.lock` | ไฟล์ตั้งค่าและล็อก dependencies ของ Cargo Workspace |
| `CHANGELOG.md` | บันทึกประวัติการเปลี่ยนแปลงในแต่ละเวอร์ชัน |
| `PROJECT_STRUCTURE.md` | เอกสารโครงสร้างและแผนผังไฟล์ของโปรเจกต์ |
| `README.md` | ภาพรวม สเปก และคำสั่งพัฒนาโปรเจกต์ |

## แนวทางการใช้งานไอคอน (Icons)

- **แหล่งไอคอนหลัก:** ใช้ไอคอน SVG จาก **[theSVG](https://thesvg.org/)** (`https://thesvg.org/`) สำหรับไอคอนในฝั่ง UI ของ `crates/fw-app/ui/` (เช่น ไอคอนบนวงล้อ Radial Wheel, ไอคอนสถานะใน Toast และไอคอนประกอบต่าง ๆ)
- **การนำไปใช้งานใน Tauri Desktop App:**
  - แนะนำให้นำไฟล์หรือโค้ด SVG จาก `https://thesvg.org/` มาจัดเก็บและใช้งานแบบ Local ภายใน `crates/fw-app/ui/` (หรือผ่านแพ็กเกจ `thesvg` หากมีการใช้ bundler) เพื่อให้แอปทำงานแบบออฟไลน์ได้สมบูรณ์โดยไม่ต้องโหลดผ่านเครือข่าย
  - ไอคอนระดับแอปพลิเคชันและ Windows System Tray (`.ico`, `.png`) จัดเก็บไว้ใน `crates/fw-app/icons/`
  - เลือก variant ของไอคอน (เช่น Monochrome / Outline / Dark mode / Glass) ให้กลมกลืนกับธีม **Modern Dark Glass** ของแอป
