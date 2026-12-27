---
trigger: always_on
description: Project maintenance rules — keep CHANGELOG.md updated on every version change and keep PROJECT_STRUCTURE.md in sync whenever files or directories change.
---

# Project Maintenance Rules

These rules always apply to every change in the `file-wheel` repository:

## 1. Update `CHANGELOG.md` on every version change
- Whenever the project version changes (in `Cargo.toml`, `crates/fw-app/tauri.conf.json`, or a new release tag), record the release in `CHANGELOG.md`.
- Use [Semantic Versioning](https://semver.org/) (`MAJOR.MINOR.PATCH`).
- Write entries in plain, easy-to-read English:
  - Give each release a short descriptive heading with its date (`## 0.2.0 (YYYY-MM-DD) - Short summary of the release`).
  - Use scannable bullet points with a **bold lead-in** explaining what changed and why it matters to the user.
  - Keep work-in-progress changes under `## Unreleased` until tagged.

## 2. Update `PROJECT_STRUCTURE.md` whenever files or structure change
- Whenever you create, move, rename, or delete a file or directory in this repository, update `PROJECT_STRUCTURE.md` in the same change.
- Keep both the directory tree and the file descriptions aligned with what actually exists on disk.
- Never leave stale or missing paths in `PROJECT_STRUCTURE.md`.

## 3. Keep Release Installer Filenames Lowercase (`file-wheel-<version>-x64-setup.exe`)
- Always keep `assetNamePattern: "file-wheel-[version]-[arch][setup][ext]"` and `includeUpdaterJson: true` in `.github/workflows/release.yml`.
- Every published Windows installer must follow the lowercase, hyphen-separated format `file-wheel-<version>-x64-setup.exe` (and `file-wheel-<version>-x64-setup.exe.sig`), with `<version>` synced automatically from the release version.
