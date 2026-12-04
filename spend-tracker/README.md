# Spend Tracker

A local-first spending tracker for macOS (Tauri 2 + React + SQLite).
All data lives in **one SQLite file on your Mac**; nothing is uploaded.

## Where your data is

`~/Library/Application Support/com.rsquare.spendtracker/spending.db`

- Daily automatic backups (last 14 kept) in a `backups/` folder next to the database.
- **Data tab**: back up to any location, move the database (e.g. to iCloud Drive), import/export CSV.
- Open the file with any SQLite tool (e.g. DB Browser for SQLite). Amounts are integer cents, dates are `YYYY-MM-DD`.
- Time Machine covers `~/Library/Application Support` by default.

## Features

Transactions (add/edit/delete/search), categories with monthly budgets, recurring monthly expenses
(auto-created when the app opens), monthly overview with charts, bank CSV import (de-duplicated), CSV export.

## Build on your Mac

Prerequisites: Xcode command line tools (`xcode-select --install`), [Rust](https://rustup.rs), Node 20+.

```bash
cd spend-tracker
npm install
npm run tauri dev      # run in development
npm run tauri build    # produces Spend Tracker.app and a .dmg in src-tauri/target/release/bundle/
```

## Layout

- `core/` – Rust storage library (schema, CRUD, recurring, CSV, backups) with unit tests: `cargo test -p spend-core`
- `src-tauri/` – Tauri shell exposing the core as commands
- `src/` – React UI. In a plain browser (`npm run dev`) it uses a localStorage demo backend; file features need the desktop app.
