---
trigger: always_on
description: Documentation and release-writing style guide for README.md, CHANGELOG.md, and GitHub Releases — plain, direct, human-readable English inspired by vodka-continued.
---

# Documentation & Release Notes Style Guide

Always follow this writing style when creating or updating `README.md`, `CHANGELOG.md`, or GitHub Release notes in the `file-wheel` repository.

## Core Voice & Tone
- **Plain, direct English:** write short, concrete sentences a regular user can scan in seconds. Avoid marketing fluff, buzzwords, or dense internal jargon.
- **Honest and specific:** state exact behavior, requirements, known limitations, and real numbers or filenames rather than vague claims.
- **Bold lead-ins:** start every bullet point with a **bold topic or outcome** followed by a concise explanation of what changed and why it matters to the user.

## 1. `README.md` Format
- Start with `# File Wheel` and a 1–2 sentence plain-English explanation of what the app does and how you trigger it.
- Follow immediately with a single quick-links line (`**[Download](...)** · **[Report a problem](...)** · **[Changelog](CHANGELOG.md)** · **[Project Structure](PROJECT_STRUCTURE.md)**`).
- Keep sections user-first and concise:
  - `## What it does` (scannable bullets with bold lead-ins)
  - `## Install` (Windows `.exe` steps + how built-in updates work)
  - `## Requirements`
  - `## Build from source` (prerequisites + short copy-pasteable PowerShell block)
  - `## Project layout` (brief workspace overview pointing to `PROJECT_STRUCTURE.md`)
  - `## License`

## 2. `CHANGELOG.md` Format
- Use `# Changelog` with a one-line subtitle.
- Give every release a descriptive heading with version, date, and a short plain-English summary:
  - `## 0.2.0 (YYYY-MM-DD) - Short summary of what matters in this release`
- Group work-in-progress items under `## Unreleased` until tagged.
- Write scannable bullets with **bold lead-ins** describing user-facing changes, fixes, and concrete behavior rather than raw commit dumps.

## 3. GitHub Release Notes Format
- Title format: `File Wheel <version>` (e.g., `File Wheel 0.1.0`).
- Structure every release note with these sections (skip sections that don't apply to a small hotfix):
  1. `## Download` — direct links to the Windows `.exe` installer and updater files (`*.exe.sig`, `latest.json`), followed by a short 1–2 sentence overview of the release.
  2. `## What's new` / `## What's included` / `## Fixes` — scannable bullets with **bold lead-ins** explaining user-visible changes clearly.
  3. `## Install` or `## How to update` — clear instructions for both existing users (**Check for Updates** in System Tray) and fresh installs.
  4. `## Good to know` — requirements, SmartScreen/antivirus reminder pointing only to the official GitHub repo, known issues (if any), and a link to open issues.
  5. `<details>` collapsible block — SHA-256 checksums table and build/test notes so technical details stay accessible without cluttering the main page.
  6. Footer — link to `CHANGELOG.md` plus GitHub's generated comparison link (`**Full Changelog**: https://github.com/COTKZA/file-wheel/compare/<prev_tag>...<new_tag>` or `/commits/<first_tag>`, generated via GitHub's previous-tag release notes generator).
