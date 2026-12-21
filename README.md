<p align="center">
  <img src="src/logo.svg" width="84" height="84" alt="JobTrace logo" />
</p>

<h1 align="center">JobTrace - Know why you got rejected</h1>

<p align="center">
  A private, local-first desktop app for macOS and Windows that tracks job applications from Gmail, scores your resume match, and highlights missing skills—without your personal data ever leaving your computer.
</p>

<p align="center">
  <a href="https://whygotrejected.moohit.in">Website</a> ·
  <a href="#features">Features</a> ·
  <a href="#quick-start">Quick Start</a> ·
  <a href="#build-from-source">Build from Source</a>
</p>

---

## Features

- **100% Local & Private:** Your emails, resume, and Google App Passwords stay on your computer. Nothing personal is uploaded to any server.
- **Multiple Gmail Accounts:** Connect as many Gmail inboxes as you use for job hunting via Google App Passwords (with a built-in step-by-step guide).
- **Automatic Sync:** Checks your connected inboxes every 5 minutes while open, or anytime you click **Sync Now**.
- **Local Decision Model:** Automatically installed on startup to classify job stages, match skills against your resume, and surface likely rejection reasons—with controls in Settings to inspect, delete, or reinstall it anytime.
- **Resume Skill Matching:** Paste your resume once to see matched and missing skills for every role.
- **Optional Community Insights:** Share strictly anonymous job stage and match-level trends (on by default, one click to disable in Settings).

## Quick Start

1. Open **JobTrace** and follow the 3-step onboarding tour.
2. In **Settings**, add one or more Gmail accounts using a 16-letter Google App Password.
3. In **Resume**, paste your resume and target roles.
4. Click **Sync Now** on the **Applications** tab.

## Project Structure

- `src/` — Lightweight HTML/CSS/JS desktop UI & flat vector logo (`logo.svg`)
- `landing/` — Static landing page deployed at `whygotrejected.moohit.in`
- `src-tauri/src/` — Rust + Tauri v2 backend:
  - `lib.rs` — App setup, Tauri commands, model lifecycle, and 5-minute sync loop
  - `gmail.rs` — Multi-account Gmail IMAP client and public link reader
  - `classifier.rs` — Local decision engine and skill matcher
  - `hardware.rs` — System capability check
  - `storage.rs` — Local SQLite storage (`rusqlite`)
  - `anonymous.rs` — PII-free anonymous trend formatter
  - `models.rs` — Shared data types

## Build from Source

### Prerequisites
- **Node.js** (18+) and **Rust** (`rustup`): https://rustup.rs/
- **macOS:** Xcode Command Line Tools (`xcode-select --install`)
- **Windows:** Visual Studio Build Tools (C++ workload) and WebView2

### Run & Build

```bash
npm install
npm run tauri dev     # Run in development mode
npm run tauri build   # Build production app (.app/.dmg on macOS, .msi/.exe on Windows)
```
