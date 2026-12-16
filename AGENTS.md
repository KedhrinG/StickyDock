# StickyDock — Agent Workspace Instructions

- **Repository:** `KedhrinG/StickyDock` (`D:\Projects\StickyDock`)
- **Author:** Kedhrin with AntiGravity (`@Kedhrin` on X)
- **Triage trigger:** Whenever the user says **"check issues"**, read `.agents/skills/check-issues/SKILL.md` and run the full GitHub Issue triage workflow on `KedhrinG/StickyDock`.
- **Windows build environment:** Always `Set-Location D:\Projects\StickyDock` (PowerShell 5.1 syntax only; use `;` instead of `&&`/`||`). For `cargo` commands, set:
  ```powershell
  $env:OPENSSL_NO_ASM = "1"
  $env:PATH = "C:\Strawberry\perl\bin;$env:PATH"
  ```
- **Fast local releases:** Prefer `npm run release:local -- patch` (runs [release-local.mjs](scripts/release-local.mjs): bumps version, builds & signs NSIS/MSI locally in ~1–2 min with `https://stickydock.kedhrin.com`, generates `latest.json`, tags & pushes, and publishes directly via `gh release create`). Automatic tag-push CI builds are disabled in `.github/workflows/release.yml` (manual `workflow_dispatch` remains available as a backup).
- **Never commit secrets:** Keep `~/.tauri/stickydock.key` and any `.env` / OAuth client secrets outside the repository.
