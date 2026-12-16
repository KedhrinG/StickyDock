# StickyDock

> Ultra-lightweight, offline-first floating sticky notes for Windows — built with **Tauri v2 (Rust)**, **Svelte 5**, **Tailwind CSS**, and **SQLite (SQLCipher)** by **Kedhrin** with **AntiGravity**.

[![Latest Release](https://img.shields.io/github/v/release/KedhrinG/StickyDock?label=Latest%20Release&color=fbbf24)](https://github.com/KedhrinG/StickyDock/releases/latest)
[![Platform](https://img.shields.io/badge/Platform-Windows%2010%2F11%20x64-0ea5e9)](#installation)
[![License: MIT](https://img.shields.io/badge/License-MIT-22c55e)](LICENSE)

🌐 **Website:** https://stickydock.kedhrin.com · 𝕏 **Follow / Contact:** [@Kedhrin](https://x.com/Kedhrin) · 🐛 **Issues & Feedback:** [GitHub Issues](https://github.com/KedhrinG/StickyDock/issues)

---

## Screenshots

![StickyDock Dock Hub (Dark Mode)](web/screenshots/dock-hub-dark.png)

<table>
  <tr>
    <td width="48%" valign="top" align="center">
      <img src="web/screenshots/floating-note-rich.png" alt="Floating Rich Sticky Note with Embedded Image & Custom Terrain Texture" />
      <br />
      <sub><strong>Floating Note:</strong> Rich formatting, checklists, inline basalt reference image, custom terrain brush texture, app link &amp; tags</sub>
    </td>
    <td width="52%" valign="top" align="center">
      <img src="web/screenshots/floating-note-textures.png" alt="StickyDock Texture, Fit & Opacity Studio" />
      <br />
      <sub><strong>Style Studio:</strong> Procedural &amp; custom textures, Tile/Fit/Cover/Stretch &amp; Texture Opacity controls</sub>
    </td>
  </tr>
</table>

<details>
<summary>View Dock Hub in Light Mode (Match OS)</summary>

![StickyDock Dock Hub (Light Mode)](web/screenshots/dock-hub-light.png)

</details>

---

## Why StickyDock?

StickyDock is designed for zero-lag daily notes on Windows: sub-second startup, minimal idle memory, zero background polling loops, and 100% open-source dependencies. SQLite (with WAL mode and FTS5 instant search) is always your live local datastore — everything works completely offline and syncs automatically when connected.

## Key Features

### Floating Notes, Taskbar & Multi-Monitor Awareness
- **Borderless Sharp-Cornered Windows:** Easy edge & corner dragging, per-note opacity (20%–100%), double-click titlebar **Roll-Up / Shade**, and magnetic edge/note snapping.
- **Windows Taskbar & Alt+Tab Support:** Open sticky notes appear in the Windows Taskbar and Alt+Tab switcher with their live note title *(configurable in Settings)*.
- **3-Layer Z-Order Control:** Switch each note between **Always on Top**, **Normal Window**, and **Pin to Desktop** (anchored behind application windows).
- **Multi-Monitor & Resolution Recovery:** Automatically detects `WM_DISPLAYCHANGE` / `WM_DPICHANGED` events so disconnecting monitors or changing resolutions won't leave notes stranded off-screen, plus 1-click **Reset Position** per note or across all notes.
- **Tray Quick View & Global Hotkeys:** Left-click the system tray icon for a popup note switcher and creator, or manage all notes in the central **Dock** hub (Masonry grid or Compact list with instant FTS5 search, group/filter by Date, Program, Color, Tag, Pinned, or Mirrored Docs).

### Rich Text, Media, Textures & Super Lightweight Mode
- **TipTap Rich Text + Raw Markdown:** Custom system font family & size per selection, bold/italic/underline/strikethrough, text & highlight colors, alignment, lists, interactive checklists, inline/block code, live Markdown input rules, and a 1-click **Rich ↔ Raw Markdown** toggle.
- **Images & Videos:** Drag-and-drop or clipboard paste directly into notes. Images auto-compress to WebP (configurable), and videos render as static poster thumbnails that only load video memory on click and unload on blur/minimize.
- **Google Noto Emoji Picker & `:shortcode:` Autocomplete:** Fast emoji search and inline `:rocket:` completion.
- **Unlimited Colors & Textures:** Full HSV/HEX/RGB picker with automatic WCAG luminance-based contrast, procedural SVG/CSS textures (*Paper Grain, Dot Grid, Ruled Lines, Graph Paper, Carbon Weave, Subtle Noise*), custom tileable PNG/SVG textures, **Tile / Fit / Cover / Stretch** modes, texture scale & **Texture Opacity** controls, plus importable/exportable `.json` **Theme Presets**.
- **Super Lightweight Mode (Global & Per-Note):** Unmounts TipTap, media nodes, and textures into a minimal `<textarea>` non-destructively (with an optional *Flatten* action).

### Active Program Awareness
- **Auto-Categorize:** Optionally tag newly created notes with your active foreground Windows application (`.exe` + friendly name via `SetWinEventHook`, 0% CPU polling), with editable app exclusion lists (`explorer.exe`, `ShellExperienceHost.exe`, `SearchHost.exe`).
- **Context-Aware Auto-Surface:** Pin a note to an app (e.g., Unreal Editor, VS Code, Chrome) so switching into that app surfaces the note automatically and leaving hides it. Closing a note window cleanly toggles **Auto-Surface OFF** without losing the app link, and Dock cards show a 1-click **Auto-Surface ON/OFF** switch.

### Local Security & Encryption (Envelope Architecture)
- **Zero-Friction or AES-256 Encrypted Vault:** Start unencrypted or encrypt your local SQLite database at any time into **SQLCipher AES-256** (and encrypted cached media blobs).
- **Unlock Options:**
  - **Master Password** (Argon2id key derivation)
  - **Windows Hello / Passkey** (`webauthn.dll` PRF on Windows 11 with graceful Windows Hello + DPAPI fallback)
  - **24-Word Zero-Knowledge Recovery Phrase** (generated locally, never uploaded)
  - **Google Account Password Recovery** *(opt-in)*: wrapped recovery key stored privately in Google Drive's hidden `appDataFolder`
- **Auto-Lock & Memory Zeroization:** Locks automatically on configurable idle timeout, Windows session lock (`Win+L`), or hotkey (`Ctrl+Alt+Shift+L`) — hiding all notes, clearing frontend state, closing the SQLCipher handle, and wiping keys via `zeroize`.

### Automatic Offline-First Sync & Google Docs Mirror
- **Local Folder Sync (Zero Account Needed):** Point StickyDock at any folder synced by OneDrive, Dropbox, Google Drive for Desktop, or a local NAS — syncs automatically on startup and within ~1.5 seconds of edits.
- **1-Click Google Drive Sync:** Sign in securely with Google via StickyDock's stateless OAuth broker (no client secrets shipped in the app), with incremental `changes.list` pull-before-push sync, pre-flight revision checks, SHA-256 media dedup, mid-edit typing protection, non-overlapping metadata auto-merge, and a side-by-side **Conflict Resolution** modal (*Keep Mine / Keep Server / Keep Both*).
- **Mirror to Google Doc:** Export rich notes + inline images directly to Google Docs with share permissions (Viewer / Commenter / Editor) and external-edit protection.

---

## Default Global Hotkeys

| Shortcut | Action |
|---|---|
| `Ctrl+Alt+N` | Create New Sticky Note |
| `Ctrl+Alt+D` | Toggle StickyDock Hub |
| `Ctrl+Alt+L` | Toggle Global Super Lightweight Mode |
| `Ctrl+Alt+H` | Show / Hide All Floating Notes |
| `Ctrl+Alt+Shift+L` | Lock Vault / Privacy Screen |

*(All hotkeys are customizable in **Settings → Global Hotkeys**.)*

---

## Installation

1. Download the latest **`StickyDock_<version>_x64-setup.exe`** (recommended) or **`.msi`** from **[GitHub Releases](https://github.com/KedhrinG/StickyDock/releases/latest)** or **[stickydock.kedhrin.com](https://stickydock.kedhrin.com)**.
2. Run the installer *(optionally enable **"Start StickyDock When Windows Boots"** during setup or in Settings)*.
3. **Windows SmartScreen Note:** Because StickyDock is an independent open-source project without a commercial Authenticode certificate, Windows may show *"Windows protected your PC"* on the initial download — click **More info → Run anyway** once. Subsequent in-app auto-updates are cryptographically signed with Ed25519 keys.

---

## Building from Source (Windows)

### Prerequisites
- [Node.js 22+](https://nodejs.org/)
- [Rust stable](https://rustup.rs/) + MSVC Build Tools
- [Strawberry Perl](https://strawberryperl.com/) *(for vendored OpenSSL / SQLCipher)* with `OPENSSL_NO_ASM=1`

### Commands
```powershell
# Install frontend dependencies
npm install

# Run Svelte typecheck
npm run check

# Run Rust tests
$env:OPENSSL_NO_ASM = "1"
$env:PATH = "C:\Strawberry\perl\bin;$env:PATH"
cargo test --manifest-path src-tauri/Cargo.toml

# Launch live development app
npm run tauri dev

# Build signed production release & publish via gh CLI
npm run release:local -- patch
```

For Google OAuth / Vercel broker self-hosting details, see [docs/VERCEL_AUTH_SETUP.md](docs/VERCEL_AUTH_SETUP.md) and [docs/GOOGLE_OAUTH_SETUP.md](docs/GOOGLE_OAUTH_SETUP.md).

---

## Feedback, Bugs & Open-Source Attribution

- **Report a Bug:** [Open a Bug Report](https://github.com/KedhrinG/StickyDock/issues/new?template=bug_report.yml)
- **Feature Ideas / Feedback:** [Submit Feedback](https://github.com/KedhrinG/StickyDock/issues/new?template=feature_request.yml)
- **Contact:** [@Kedhrin on X](https://x.com/Kedhrin)
- **Emoji Artwork & Shortcodes:** [Google Noto Emoji](https://github.com/googlefonts/noto-emoji) (Apache License 2.0 / SIL OFL 1.1)
- **License:** [MIT License](LICENSE) — © 2026 Kedhrin
