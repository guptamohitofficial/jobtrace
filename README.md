# JobTrace

Lightweight, local-first Windows desktop app built with **Tauri v2 + Rust** to track job applications from Gmail and analyze why applications get rejected — without creating an account or sending private emails/credentials to any external server.

## Features
- **Gmail App Password Sync (IMAP over TLS):** Connects directly to `imap.gmail.com:993`, reads only unprocessed emails, and runs every **5 minutes** while the app is open (plus a manual **Sync Now** button).
- **Hardware-Aware Fast Decision Engine:** Checks for **8+ GB RAM** and a **2020+ CPU** (e.g., Intel 10th gen+ / AMD Ryzen 4000+). Meets spec → enables fast local decision mode; below spec → falls back to lightweight keyword matching.
- **Public Link Context Reading:** Extracts publicly accessible URLs from job emails (with strict timeout & size caps) and combines their content with the email body for classification.
- **Local Resume Profiling & Match Scoring:** Stores your resume and description in local SQLite (`jobtrace.db`), extracts skills, scores each job, and highlights skill gaps/rejection hints.
- **Opt-In Anonymous Insights:** Toggleable in Settings. When enabled, prepares strictly anonymous outcome buckets (no PII, no email text, no credentials) for crowdsourced rejection benchmarking.

## Project Structure
- `src/` — Minimal zero-framework HTML/CSS/JS UI
- `src-tauri/src/`
  - `lib.rs` — Tauri commands & 5-minute background sync loop
  - `hardware.rs` — RAM/CPU spec detection
  - `gmail.rs` — IMAP over TLS client + public link fetcher
  - `classifier.rs` — Fast decision & keyword-fallback engine + match scorer
  - `storage.rs` — Local SQLite persistence (`rusqlite` bundled)
  - `anonymous.rs` — Strict PII-free anonymous insight serializer
  - `models.rs` — Shared data structures

## Prerequisites & Run on Windows
1. Install Rust (`rustup`): https://rustup.rs/
2. Install Visual Studio Build Tools (C++ workload) & WebView2 (included on Windows 11).
3. In this folder:
   ```powershell
   npm install
   npm run tauri dev
   ```
4. Build Windows installer (`.msi` / `.exe`):
   ```powershell
   npm run tauri build
   ```
