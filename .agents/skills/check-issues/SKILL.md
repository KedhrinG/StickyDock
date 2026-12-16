---
name: check-issues
description: >-
  Fetch and triage open GitHub Issues on KedhrinG/StickyDock. Activate whenever the user says
  "check issues", "triage issues", "check bug reports", or asks to review user feedback.
---

# Check & Triage StickyDock GitHub Issues

Follow this exact procedure whenever the user says **"check issues"** (or asks to review bug reports/feedback on StickyDock):

## Step 1: Fetch Open Issues & Recent Activity

Run via `run_command` (PowerShell):

```powershell
Set-Location D:\Projects\StickyDock; gh issue list --repo KedhrinG/StickyDock --state open --limit 50 --json number,title,body,author,labels,createdAt,updatedAt,comments
```

If any issue needs full comment threads or more detail, fetch it with:

```powershell
gh issue view <number> --repo KedhrinG/StickyDock --json number,title,body,author,labels,comments
```

## Step 2: Classify, Filter & Deduplicate

Evaluate every open issue carefully and assign one category + priority:

- **P0 — Critical / Data Loss / Crash / Security:** Crashes, freezes, note data loss, broken vault encryption/unlock, broken updater, OAuth completely broken.
- **P1 — High-Priority Bug:** Broken core feature (sync failure, monitor clipping, editor/formatting bug, hotkey failure, z-order/auto-surface defect) with clear repro.
- **P2 — Polish / UX Friction:** Minor UI annoyance, layout issue, small paper cut.
- **Feature Request / Enhancement:** Valid user idea or workflow improvement worth considering.
- **Duplicate:** Same underlying issue as an existing issue (note which `#id` it duplicates).
- **Needs Info:** Vague report missing version/steps (draft a short polite reply asking for StickyDock version + repro steps).
- **Spam / Nonsense / Off-Topic:** Gibberish, promo links, SEO spam, empty low-effort troll posts, or completely unrelated content. Flag clearly for quick close/lock without wasting dev time.

## Step 3: Present a Concise Triage Report

Present results to the user in this clean structure:

1. **Quick Summary:** Total open issues (`N` total: `X` P0/P1 bugs, `Y` polish/features, `Z` spam/noise).
2. **High-Priority Action List (P0 & P1):** Ranked list with `#number`, title, 1-line root-cause guess (if obvious from the repo), and whether you recommend fixing it now.
3. **Polish & Feature Requests:** Compact bullet list sorted by user value.
4. **Spam / Nonsense / Duplicates (Safe to Close):** List `#numbers` + reason, and offer to close/label them with `gh issue close` / `gh issue edit` if the user approves (never auto-close/delete issues without asking first!).
