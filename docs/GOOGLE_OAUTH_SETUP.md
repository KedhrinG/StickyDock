# Google OAuth 2.0 Setup Guide for StickyDock

StickyDock uses **OAuth 2.0 with PKCE + Localhost Loopback (`http://127.0.0.1:<port>/callback`)** and stores refresh tokens securely in **Windows Credential Manager** via the `keyring` crate.

Because StickyDock is a standalone, local-first desktop app without a central SaaS server, you supply your own Google Cloud OAuth Client ID (free tier).

---

## 1. Create a Google Cloud Project
1. Go to the [Google Cloud Console](https://console.cloud.google.com/).
2. Create a new project (e.g., `StickyDock Personal Sync`).

---

## 2. Enable Required APIs
In **APIs & Services -> Library**, enable both:
- **Google Drive API** (`drive.googleapis.com`)
- **Google Docs API** (`docs.googleapis.com`)

---

## 3. Configure the OAuth Consent Screen
1. Go to **APIs & Services -> OAuth consent screen**.
2. Choose **External** (or **Internal** if using Google Workspace) and fill in the app name (`StickyDock`) and your support email.
3. Under **Scopes**, add the minimum required scopes:
   - `https://www.googleapis.com/auth/drive.file` — access only files/folders created by StickyDock (`StickyDock/notes`, `StickyDock/media`, and mirrored Google Docs).
   - `https://www.googleapis.com/auth/drive.appdata` — access the hidden app-only `appDataFolder` for optional `recovery_key.json` password recovery.
   - `https://www.googleapis.com/auth/userinfo.email` — display the connected Google Account email in Settings.
4. If the app is in **Testing** mode, add your Google Account(s) under **Test users**.

---

## 4. Create a Desktop App OAuth Client ID
1. Go to **APIs & Services -> Credentials -> Create Credentials -> OAuth client ID**.
2. Select **Application type: Desktop app**.
3. Name it `StickyDock Windows Desktop` and click **Create**.
4. Copy the **Client ID** (`xxxx.apps.googleusercontent.com`) and (if provided for your Desktop client) **Client Secret**.

> **Note:** Desktop app clients in Google Cloud automatically permit loopback redirects to `http://127.0.0.1:<ephemeral-port>/callback`, which StickyDock binds dynamically during sign-in.

---

## 5. Connect StickyDock
1. Open **StickyDock -> Settings -> Google Drive Sync, Docs & Recovery**.
2. Paste your **OAuth Client ID** (and optional **Client Secret**) and click **Save Settings** or **Sign in with Google (PKCE)**.
3. Complete sign-in in your browser.
4. Once connected:
   - Click **Sync** in the Dock toolbar for offline-first pull-before-push sync.
   - Use **Enable Recovery** (when Vault Encryption is active) to back up your recovery key to Drive's hidden `appDataFolder`.
   - Click the **Google Doc** icon on any sticky note footer to mirror it to Google Docs and manage Viewer/Commenter/Editor sharing links.
