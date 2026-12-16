# Vercel Google OAuth Broker Setup (1-Click Public Sign-In)

The `/web` folder contains:
- StickyDock's public landing page (`/`) and Privacy Policy (`/privacy`) + Terms (`/terms`) needed for Google Cloud **Brand Verification**.
- Three zero-dependency Vercel Serverless Functions (`/api/auth/google/start`, `/callback`, `/refresh`) that keep your Google Client Secret **off users' PCs** while giving every user a true **1-click "Sign in with Google"** button.

---

## Step 1: Deploy `/web` on Vercel (~1 minute)
1. Go to **[vercel.com/new](https://vercel.com/new)** and import **`KedhrinG/StickyDock`**.
2. Set **Root Directory** to `web`.
3. Click **Deploy** (Framework Preset: **Other**, no build command needed).
4. Copy your live Vercel URL (e.g. `https://stickydock.vercel.app`).

---

## Step 2: Create Google Web OAuth Client (~2 minutes)
1. Open **[Google Cloud Console → APIs & Services → Library](https://console.cloud.google.com/apis/library)**, create/select a project (`StickyDock`), and enable:
   - **Google Drive API**
   - **Google Docs API**
2. Go to **Google Auth Platform → Branding / Consent Screen**:
   - **App name:** `StickyDock`
   - **Application home page:** `https://<your-vercel-domain>/`
   - **Privacy policy link:** `https://<your-vercel-domain>/privacy`
   - **Terms of service link:** `https://<your-vercel-domain>/terms`
3. Under **Audience / Scopes**, add:
   - `.../auth/drive.file`
   - `.../auth/drive.appdata`
   - `.../auth/userinfo.email`
4. Go to **Clients → Create Client → Web application**:
   - **Name:** `StickyDock Vercel Broker`
   - **Authorized redirect URI:** `https://<your-vercel-domain>/api/auth/google/callback`
   - Copy the **Client ID** and **Client Secret**.

---

## Step 3: Add Env Vars in Vercel
1. In your Vercel project → **Settings → Environment Variables**, add:
   - `GOOGLE_CLIENT_ID` = `<your Web Client ID>`
   - `GOOGLE_CLIENT_SECRET` = `<your Web Client Secret>`
2. Trigger a **Redeploy** in Vercel so the live functions load the new env vars.

---

## Step 4: Bake Your Vercel URL Into StickyDock Releases
1. Go to GitHub: **`KedhrinG/StickyDock` → Settings → Secrets and variables → Actions → New repository secret**.
2. Add:
   - Name: `STICKYDOCK_AUTH_BROKER_URL`
   - Value: `https://<your-vercel-domain>` (no trailing slash)
3. From then on, every StickyDock release ships with 1-button **Sign in with Google** working automatically for every user!

> *(In StickyDock `v0.1.4+`, you can also test your Vercel URL right away by pasting it once under **Settings → Google Sync → Advanced / Self-Host Auth URL** before pushing a new release.)*

---

## Step 5: Publish for All Public Users
When ready for strangers to sign in without being listed as Test Users, open Google Cloud Console → **Audience → Publish App** and click **Submit for Verification**. Because StickyDock only uses **non-sensitive** scopes (`drive.file`, `drive.appdata`, `userinfo.email`), Google does **not** require any paid CASA security audit — only free brand verification of your Vercel privacy page.
