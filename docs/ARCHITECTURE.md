# StickyDock Architecture & Directory Tree

StickyDock is an ultra-lightweight, offline-first Windows desktop sticky note application built on **Tauri v2 (Rust)**, **Svelte 5 + TypeScript + Tailwind CSS v4**, and **SQLite / SQLCipher**.

## Design Principles
1. **Zero Polling Loops:** All state updates flow through event-driven Win32 hooks (Phase 5), Tauri window events, and reactive IPC events (`notes:changed`, `note:window_state`, `settings:changed`, `vault:locked`).
2. **Local-First & Offline-Ready:** SQLite (with SQLCipher AES-256 encryption + WAL mode + FTS5) is always the live datastore. Cloud sync uses an outbox (`sync_queue`) with pull-before-push reconciliation.
3. **Strict Device vs. Synced Separation:** Note content, styling, and tags live in `notes` (synced); window coordinates, monitor IDs, roll-up state, and Z-order live strictly in `local_window_state` (never synced across machines).
4. **Minimal Memory Footprint:** Lean per-note borderless webviews, release LTO/`opt-level = "s"`, non-destructive Super Lightweight Mode, and lazy media loading.

---

## Complete 6-Phase Directory Tree

```text
StickyDock/
├── docs/
│   ├── ARCHITECTURE.md              # Architecture & directory blueprint (Phase 1)
│   └── GOOGLE_OAUTH_SETUP.md        # Google Cloud OAuth PKCE & API setup (Phase 6)
├── public/
│   └── noto-emoji/                  # Bundled Google Noto Emoji assets & index (Phase 3)
├── scripts/
│   └── gen-icons.mjs                # Zero-dependency PNG/ICO app icon generator (Phase 1)
├── src/                             # Svelte 5 + TypeScript + Tailwind CSS v4 frontend
│   ├── app.css                      # Tailwind v4 entry, transparent window rules, scrollbars
│   ├── main.ts                      # Svelte 5 mount entry
│   ├── App.svelte                   # Hash router (#/dock, #/note/:id, #/lock)
│   ├── lib/
│   │   ├── api/
│   │   │   ├── types.ts             # Shared TypeScript interfaces matching Rust models
│   │   │   └── tauri.ts             # Typed Tauri invoke & event subscription wrappers
│   │   ├── stores/
│   │   │   ├── notes.svelte.ts      # Reactive notes & filters store (Svelte 5 runes)
│   │   │   └── settings.svelte.ts   # Reactive app settings & theme presets store
│   │   ├── utils/
│   │   │   └── contrast.ts          # WCAG 2.1 luminance auto-contrast palette generator
│   │   └── components/
│   │       ├── DockHeader.svelte    # Search bar, view toggle, lightweight toggle, New Note
│   │       ├── DockFilters.svelte   # Quick-create presets + group/filter pills
│   │       ├── NoteCard.svelte      # Dock grid/list card with hover actions
│   │       ├── StickyTitlebar.svelte# Borderless drag bar, Z-layer, palette, roll-up
│   │       ├── SettingsModal.svelte # Hotkeys, tray, diagnostics, phase controls
│   │       └── AboutModal.svelte    # Open-source credits & Noto Emoji license links
│   └── routes/
│       ├── DockView.svelte          # Central Dock Mode hub (/dock)
│       ├── NoteView.svelte          # Floating sticky note window (/note/:id)
│       └── LockView.svelte          # Vault unlock & recovery screen (/lock)
├── src-tauri/
│   ├── build.rs                     # Tauri build script
│   ├── Cargo.toml                   # Rust manifest (Tauri v2, SQLCipher, Win32, crypto)
│   ├── tauri.conf.json              # Multi-window config, CSP, bundle metadata
│   ├── capabilities/
│   │   └── default.json             # Tauri v2 ACL permissions for Dock & Note windows
│   ├── icons/
│   │   ├── 32x32.png
│   │   ├── 128x128.png
│   │   ├── 128x128@2x.png
│   │   └── icon.ico
│   ├── sql/
│   │   └── schema.sql               # Complete 6-phase SQLite/SQLCipher + FTS5 schema
│   └── src/
│       ├── main.rs                  # Windows subsystem entry calling stickydock_lib::run()
│       ├── lib.rs                   # AppState, startup lifecycle, command registration
│       ├── error.rs                 # AppError enum with serde::Serialize
│       ├── models.rs                # Note, LocalWindowState, ThemePreset, AppSettings
│       ├── hotkeys.rs               # Global shortcut registration & live rebinding
│       ├── db/
│       │   ├── mod.rs               # SQLCipher/WAL connection manager & unit tests
│       │   ├── notes.rs             # Notes CRUD, SHA-256 canonical hash, FTS5 search
│       │   ├── window_state.rs      # Device-only local_window_state persistence
│       │   ├── settings.rs          # app_settings & theme_presets persistence
│       │   └── sync_queue.rs        # Offline outbox queue helpers
│       ├── windowing/
│       │   ├── mod.rs               # Multi-window manager, roll-up, magnetic snap
│       │   ├── win32.rs             # Win32 3-layer Z-order (Top / Normal / Desktop pin)
│       │   └── tray.rs              # System tray icon & menu actions
│       ├── commands/
│       │   ├── mod.rs               # Tauri command exports
│       │   ├── notes.rs             # Note IPC handlers
│       │   ├── windows.rs           # Window IPC handlers
│       │   └── settings.rs          # Settings, presets & SQLCipher diagnostics IPC
│       ├── security/                # [Phase 2] Envelope DEK, Argon2id, WebAuthn/Hello, zeroize
│       ├── tracker/                 # [Phase 5] Win32 SetWinEventHook foreground tracker
│       └── sync/                    # [Phase 6] Google OAuth PKCE, Drive v3 sync, Docs mirror
├── index.html
├── package.json
├── svelte.config.js
├── tsconfig.json
└── vite.config.ts
```

---

## Data & Event Flow (Phase 1)

```text
  [Svelte 5 Windows: /dock, /note/:id, /lock]
        │  invoke(...)                   ▲  listen("notes:changed" | "note:window_state" | ...)
        ▼                                │
  [Tauri IPC Commands (src/commands/)] ──┴──► [Tauri Event Bus]
        │
        ├──► [Database (src/db/)] ──► SQLite / SQLCipher (WAL + FTS5 + sync_queue)
        └──► [Windowing (src/windowing/)] ──► WebviewWindowBuilder + Win32 Z-Order Subclass
```
