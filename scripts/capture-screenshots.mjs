import { execFileSync, spawn } from "node:child_process";
import fs from "node:fs";
import http from "node:http";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const rootDir = path.resolve(__dirname, "..");
const distDir = path.join(rootDir, "dist");
const outDir = path.join(rootDir, "web", "screenshots");

const ROCK_IMG_PATH = process.env.DEMO_ROCK_IMG || "";
const TERRAIN_TEX_PATH = process.env.DEMO_TERRAIN_TEX || "";

const ROCK_SHA = "1".repeat(64);
const TERRAIN_SHA = "2".repeat(64);

function findBrowser() {
  const candidates = [
    "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe",
    "C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe",
    "C:\\Program Files\\Microsoft\\Edge\\Application\\msedge.exe",
  ];
  for (const p of candidates) {
    if (fs.existsSync(p)) return p;
  }
  throw new Error("Could not find Chrome or Edge for headless screenshot capture.");
}

const MIME_TYPES = {
  ".html": "text/html; charset=utf-8",
  ".js": "application/javascript; charset=utf-8",
  ".css": "text/css; charset=utf-8",
  ".svg": "image/svg+xml",
  ".png": "image/png",
  ".jpg": "image/jpeg",
  ".jpeg": "image/jpeg",
  ".woff2": "font/woff2",
  ".json": "application/json; charset=utf-8",
};

function buildMockTauriScript() {
  const now = Math.floor(Date.now() / 1000);

  const customTextures = [
    {
      id: "terrain-alpha",
      name: "Terrain Brush 588477",
      sha256: TERRAIN_SHA,
      ext: "png",
      createdAt: now - 3600,
    },
  ];

  const presets = [
    {
      id: "preset-yellow",
      name: "Sunlit Post-It",
      colorHex: "#FEF08A",
      textureId: "paper_grain",
      fontFamily: "Segoe UI",
      fontSize: 14,
      opacity: 1,
      defaultLightweight: false,
      isBuiltin: true,
      sortOrder: 1,
      updatedAt: now,
    },
    {
      id: "preset-slate",
      name: "Midnight Code",
      colorHex: "#1E293B",
      textureId: "carbon_weave?opacity=55",
      fontFamily: "Consolas",
      fontSize: 13,
      opacity: 1,
      defaultLightweight: false,
      isBuiltin: true,
      sortOrder: 2,
      updatedAt: now,
    },
    {
      id: "preset-mint",
      name: "Mint Dot Grid",
      colorHex: "#BBF7D0",
      textureId: "dot_grid",
      fontFamily: "Segoe UI",
      fontSize: 14,
      opacity: 1,
      defaultLightweight: false,
      isBuiltin: true,
      sortOrder: 3,
      updatedAt: now,
    },
    {
      id: "preset-sky",
      name: "Sky Blueprint",
      colorHex: "#BAE6FD",
      textureId: "graph_paper?opacity=75",
      fontFamily: "Segoe UI",
      fontSize: 14,
      opacity: 1,
      defaultLightweight: false,
      isBuiltin: true,
      sortOrder: 4,
      updatedAt: now,
    },
    {
      id: "preset-rose",
      name: "Blush Ruled",
      colorHex: "#FECDD3",
      textureId: "ruled_lines",
      fontFamily: "Georgia",
      fontSize: 14,
      opacity: 1,
      defaultLightweight: false,
      isBuiltin: true,
      sortOrder: 5,
      updatedAt: now,
    },
    {
      id: "preset-lavender",
      name: "Lavender Sketch",
      colorHex: "#DDD6FE",
      textureId: "subtle_noise",
      fontFamily: "Segoe UI",
      fontSize: 14,
      opacity: 1,
      defaultLightweight: false,
      isBuiltin: true,
      sortOrder: 6,
      updatedAt: now,
    },
  ];

  const makeBasaltDoc = () => ({
    type: "doc",
    content: [
      {
        type: "heading",
        attrs: { level: 3 },
        content: [{ type: "text", text: "Basalt Cliff — Terrain Layer & Material Ref 🪨" }],
      },
      {
        type: "paragraph",
        content: [
          { type: "text", text: "Paint cliff crevices using " },
          {
            type: "text",
            marks: [{ type: "bold" }, { type: "textStyle", attrs: { color: "#FBBF24" } }],
            text: "Brush 588477 alpha",
          },
          { type: "text", text: " at " },
          { type: "text", marks: [{ type: "code" }], text: "SlopeAngle > 38°" },
          { type: "text", text: " · Keep specular roughness " },
          {
            type: "text",
            marks: [{ type: "highlight", attrs: { color: "#1D4ED8" } }],
            text: "0.42 – 0.76",
          },
          { type: "text", text: "." },
        ],
      },
      {
        type: "taskList",
        content: [
          {
            type: "taskItem",
            attrs: { checked: true },
            content: [{ type: "paragraph", content: [{ type: "text", text: "Bake slope curvature mask & micro-normal" }] }],
          },
          {
            type: "taskItem",
            attrs: { checked: true },
            content: [{ type: "paragraph", content: [{ type: "text", text: "Blend moss layer in recessed cracks" }] }],
          },
          {
            type: "taskItem",
            attrs: { checked: false },
            content: [{ type: "paragraph", content: [{ type: "text", text: "Verify LOD1 silhouette against rim light" }] }],
          },
        ],
      },
      {
        type: "image",
        attrs: {
          src: `/__demo_media__/${ROCK_SHA}`,
          alt: "Basalt cliff material reference",
        },
      },
    ],
  });

  const makeReleaseDoc = () => ({
    type: "doc",
    content: [
      {
        type: "paragraph",
        content: [
          { type: "text", marks: [{ type: "bold" }], text: "Pre-flight QA before tagging " },
          { type: "text", marks: [{ type: "code" }], text: "v0.1.9" },
          { type: "text", text: " 🚀" },
        ],
      },
      {
        type: "taskList",
        content: [
          {
            type: "taskItem",
            attrs: { checked: true },
            content: [{ type: "paragraph", content: [{ type: "text", text: "Multi-monitor disconnect & DPI recovery" }] }],
          },
          {
            type: "taskItem",
            attrs: { checked: true },
            content: [{ type: "paragraph", content: [{ type: "text", text: "Instant Google Drive & folder auto-sync" }] }],
          },
          {
            type: "taskItem",
            attrs: { checked: false },
            content: [{ type: "paragraph", content: [{ type: "text", text: "Final smoke test on clean Windows VM" }] }],
          },
        ],
      },
    ],
  });

  const makeShaderDoc = () => ({
    type: "doc",
    content: [
      {
        type: "paragraph",
        content: [
          { type: "text", text: "Quick world-aligned triplanar falloff helper for cliff strata:" },
        ],
      },
      {
        type: "codeBlock",
        content: [
          {
            type: "text",
            text: "float3 blend = pow(abs(worldNormal), 6.0);\nblend /= dot(blend, float3(1, 1, 1));",
          },
        ],
      },
      {
        type: "paragraph",
        content: [
          {
            type: "text",
            marks: [{ type: "textStyle", attrs: { color: "#93C5FD" } }],
            text: "Auto-surfaces automatically when VS Code is focused ✨",
          },
        ],
      },
    ],
  });

  const makeStandupDoc = () => ({
    type: "doc",
    content: [
      {
        type: "bulletList",
        content: [
          {
            type: "listItem",
            content: [
              {
                type: "paragraph",
                content: [
                  { type: "text", marks: [{ type: "bold" }], text: "Lighting pass:" },
                  { type: "text", text: " volumetric fog tweaked for dusk biome" },
                ],
              },
            ],
          },
          {
            type: "listItem",
            content: [
              {
                type: "paragraph",
                content: [
                  { type: "text", marks: [{ type: "bold" }], text: "Export:" },
                  { type: "text", text: " mirrored notes directly to shared Google Doc 📄" },
                ],
              },
            ],
          },
          {
            type: "listItem",
            content: [
              {
                type: "paragraph",
                content: [
                  { type: "text", marks: [{ type: "highlight", attrs: { color: "#FEF08A" } }], text: "Review terrain splats" },
                  { type: "text", text: " @ 2:30 PM" },
                ],
              },
            ],
          },
        ],
      },
    ],
  });

  const makeArtDoc = () => ({
    type: "doc",
    content: [
      {
        type: "paragraph",
        content: [
          { type: "text", text: "Key contrast notes from dailies 🎨:" },
        ],
      },
      {
        type: "bulletList",
        content: [
          {
            type: "listItem",
            content: [{ type: "paragraph", content: [{ type: "text", text: "Warm bounce fill (3200K) under overhang arches" }] }],
          },
          {
            type: "listItem",
            content: [{ type: "paragraph", content: [{ type: "text", text: "Wet basalt puddles along lower ridge trail" }] }],
          },
        ],
      },
    ],
  });

  const makeCliDoc = () => ({
    type: "doc",
    content: [
      {
        type: "paragraph",
        content: [
          { type: "text", text: "Fast release build: " },
          { type: "text", marks: [{ type: "code" }], text: "npm run release:local -- patch" },
        ],
      },
      {
        type: "paragraph",
        content: [
          { type: "text", text: "SQLite verify: " },
          { type: "text", marks: [{ type: "code" }], text: "PRAGMA cipher_version;" },
        ],
      },
    ],
  });

  const makeIdeasDoc = () => ({
    type: "doc",
    content: [
      {
        type: "bulletList",
        content: [
          {
            type: "listItem",
            content: [{ type: "paragraph", content: [{ type: "text", text: "Procedural crack decals on sharp cliff angles ⛰️" }] }],
          },
          {
            type: "listItem",
            content: [{ type: "paragraph", content: [{ type: "text", text: "Keyboard chord macro for instant wireframe toggle ⚡" }] }],
          },
        ],
      },
    ],
  });

  const notes = [
    {
      id: "note-basalt",
      title: "Basalt Cliff Material & Terrain Ref",
      contentJson: JSON.stringify(makeBasaltDoc()),
      contentMarkdown: "",
      plainText:
        "Basalt Cliff — Terrain Layer & Material Ref\nPaint cliff crevices using Brush 588477 alpha at SlopeAngle > 38° · Keep specular roughness 0.42 – 0.76.",
      isLightweight: false,
      colorHex: "#1E293B",
      textureId: "custom:terrain-alpha?mode=cover&opacity=22",
      fontFamily: "Segoe UI",
      fontSize: 13,
      opacity: 1,
      themePresetId: null,
      isPinned: true,
      isArchived: false,
      tags: ["terrain", "materials", "ue5"],
      appExe: "UnrealEditor.exe",
      appFriendlyName: "Unreal Editor",
      appWindowTitle: "CliffPass_Main - Unreal Editor",
      autoSurface: true,
      baseHash: "a1",
      localHash: "a1",
      driveFileId: "drv-1",
      lastSyncedRevisionId: "rev-1",
      remotePendingJson: null,
      hasConflict: false,
      linkedDocId: "doc-basalt",
      linkedDocRevisionId: "drev-1",
      linkedDocUrl: "https://docs.google.com/document/d/demo",
      createdAt: now - 7200,
      updatedAt: now - 120,
      deletedAt: null,
      windowState: {
        noteId: "note-basalt",
        isOpen: true,
        x: 120,
        y: 80,
        width: 440,
        height: 580,
        expandedHeight: 580,
        monitorId: "DISPLAY1",
        zLayer: "top",
        isRolledUp: false,
        updatedAt: now - 120,
      },
    },
    {
      id: "note-release",
      title: "Release Checklist — v0.1.9",
      contentJson: JSON.stringify(makeReleaseDoc()),
      contentMarkdown: "",
      plainText:
        "Pre-flight QA before tagging v0.1.9\nMulti-monitor disconnect & DPI recovery\nInstant Google Drive & folder auto-sync",
      isLightweight: false,
      colorHex: "#FEF08A",
      textureId: "paper_grain?opacity=85",
      fontFamily: "Segoe UI",
      fontSize: 14,
      opacity: 1,
      themePresetId: "preset-yellow",
      isPinned: true,
      isArchived: false,
      tags: ["release", "qa"],
      appExe: null,
      appFriendlyName: null,
      appWindowTitle: null,
      autoSurface: false,
      baseHash: "b1",
      localHash: "b1",
      driveFileId: "drv-2",
      lastSyncedRevisionId: "rev-2",
      remotePendingJson: null,
      hasConflict: false,
      linkedDocId: null,
      linkedDocRevisionId: null,
      linkedDocUrl: null,
      createdAt: now - 14400,
      updatedAt: now - 480,
      deletedAt: null,
      windowState: {
        noteId: "note-release",
        isOpen: true,
        x: 600,
        y: 120,
        width: 340,
        height: 320,
        expandedHeight: 320,
        monitorId: "DISPLAY1",
        zLayer: "normal",
        isRolledUp: false,
        updatedAt: now - 480,
      },
    },
    {
      id: "note-shader",
      title: "HLSL Triplanar Falloff",
      contentJson: JSON.stringify(makeShaderDoc()),
      contentMarkdown: "",
      plainText:
        "Quick world-aligned triplanar falloff helper for cliff strata:\nfloat3 blend = pow(abs(worldNormal), 6.0);",
      isLightweight: false,
      colorHex: "#0F172A",
      textureId: "carbon_weave?opacity=65",
      fontFamily: "Consolas",
      fontSize: 13,
      opacity: 1,
      themePresetId: "preset-slate",
      isPinned: false,
      isArchived: false,
      tags: ["shaders", "hlsl"],
      appExe: "Code.exe",
      appFriendlyName: "VS Code",
      appWindowTitle: "triplanar.usf - Visual Studio Code",
      autoSurface: true,
      baseHash: "c1",
      localHash: "c1",
      driveFileId: null,
      lastSyncedRevisionId: null,
      remotePendingJson: null,
      hasConflict: false,
      linkedDocId: null,
      linkedDocRevisionId: null,
      linkedDocUrl: null,
      createdAt: now - 25000,
      updatedAt: now - 1800,
      deletedAt: null,
      windowState: null,
    },
    {
      id: "note-standup",
      title: "Sprint Standup & Sync",
      contentJson: JSON.stringify(makeStandupDoc()),
      contentMarkdown: "",
      plainText:
        "Lighting pass: volumetric fog tweaked for dusk biome\nExport: mirrored notes directly to shared Google Doc",
      isLightweight: false,
      colorHex: "#BBF7D0",
      textureId: "dot_grid?opacity=80",
      fontFamily: "Segoe UI",
      fontSize: 14,
      opacity: 1,
      themePresetId: "preset-mint",
      isPinned: false,
      isArchived: false,
      tags: ["team", "sprint"],
      appExe: null,
      appFriendlyName: null,
      appWindowTitle: null,
      autoSurface: false,
      baseHash: "d1",
      localHash: "d1",
      driveFileId: "drv-4",
      lastSyncedRevisionId: "rev-4",
      remotePendingJson: null,
      hasConflict: false,
      linkedDocId: "doc-standup",
      linkedDocRevisionId: "drev-2",
      linkedDocUrl: "https://docs.google.com/document/d/demo2",
      createdAt: now - 40000,
      updatedAt: now - 3600,
      deletedAt: null,
      windowState: null,
    },
    {
      id: "note-art",
      title: "Lighting & Art Direction",
      contentJson: JSON.stringify(makeArtDoc()),
      contentMarkdown: "",
      plainText:
        "Key contrast notes from dailies:\nWarm bounce fill (3200K) under overhang arches\nWet basalt puddles along lower ridge trail",
      isLightweight: false,
      colorHex: "#DDD6FE",
      textureId: "ruled_lines?opacity=75",
      fontFamily: "Segoe UI",
      fontSize: 14,
      opacity: 1,
      themePresetId: "preset-lavender",
      isPinned: false,
      isArchived: false,
      tags: ["art", "lighting"],
      appExe: "Blender.exe",
      appFriendlyName: "Blender",
      appWindowTitle: "CliffStudy.blend",
      autoSurface: false,
      baseHash: "e1",
      localHash: "e1",
      driveFileId: null,
      lastSyncedRevisionId: null,
      remotePendingJson: null,
      hasConflict: false,
      linkedDocId: null,
      linkedDocRevisionId: null,
      linkedDocUrl: null,
      createdAt: now - 72000,
      updatedAt: now - 9200,
      deletedAt: null,
      windowState: null,
    },
    {
      id: "note-cli",
      title: "Build & Vault Snippets",
      contentJson: JSON.stringify(makeCliDoc()),
      contentMarkdown: "",
      plainText: "Fast release build: npm run release:local -- patch\nSQLite verify: PRAGMA cipher_version;",
      isLightweight: false,
      colorHex: "#BAE6FD",
      textureId: "graph_paper?opacity=75",
      fontFamily: "Segoe UI",
      fontSize: 14,
      opacity: 1,
      themePresetId: "preset-sky",
      isPinned: false,
      isArchived: false,
      tags: ["cli", "dev"],
      appExe: "WindowsTerminal.exe",
      appFriendlyName: "Windows Terminal",
      appWindowTitle: "PowerShell",
      autoSurface: false,
      baseHash: "f1",
      localHash: "f1",
      driveFileId: null,
      lastSyncedRevisionId: null,
      remotePendingJson: null,
      hasConflict: false,
      linkedDocId: null,
      linkedDocRevisionId: null,
      linkedDocUrl: null,
      createdAt: now - 95000,
      updatedAt: now - 16000,
      deletedAt: null,
      windowState: null,
    },
    {
      id: "note-errands",
      title: "Quick Plain-Text Scratchpad",
      contentJson: "{\"type\":\"doc\",\"content\":[{\"type\":\"paragraph\"}]}",
      contentMarkdown: "",
      plainText:
        "- Pick up USB-C NVMe enclosure\n- Benchmark cold start (<400ms)\n- Export terrain brush pack alpha PNGs",
      isLightweight: true,
      colorHex: "#FED7AA",
      textureId: "none",
      fontFamily: "Segoe UI",
      fontSize: 14,
      opacity: 1,
      themePresetId: null,
      isPinned: false,
      isArchived: false,
      tags: ["scratch"],
      appExe: null,
      appFriendlyName: null,
      appWindowTitle: null,
      autoSurface: false,
      baseHash: "g1",
      localHash: "g1",
      driveFileId: null,
      lastSyncedRevisionId: null,
      remotePendingJson: null,
      hasConflict: false,
      linkedDocId: null,
      linkedDocRevisionId: null,
      linkedDocUrl: null,
      createdAt: now - 130000,
      updatedAt: now - 28000,
      deletedAt: null,
      windowState: null,
    },
    {
      id: "note-ideas",
      title: "Prototype Roadmap",
      contentJson: JSON.stringify(makeIdeasDoc()),
      contentMarkdown: "",
      plainText:
        "Procedural crack decals on sharp cliff angles\nKeyboard chord macro for instant wireframe toggle",
      isLightweight: false,
      colorHex: "#FECDD3",
      textureId: "subtle_noise?opacity=75",
      fontFamily: "Segoe UI",
      fontSize: 14,
      opacity: 1,
      themePresetId: "preset-rose",
      isPinned: false,
      isArchived: false,
      tags: ["ideas"],
      appExe: null,
      appFriendlyName: null,
      appWindowTitle: null,
      autoSurface: false,
      baseHash: "h1",
      localHash: "h1",
      driveFileId: null,
      lastSyncedRevisionId: null,
      remotePendingJson: null,
      hasConflict: false,
      linkedDocId: null,
      linkedDocRevisionId: null,
      linkedDocUrl: null,
      createdAt: now - 160000,
      updatedAt: now - 42000,
      deletedAt: null,
      windowState: null,
    },
  ];

  return `
  <script>
  (function() {
    const params = new URLSearchParams(window.location.search);
    const theme = params.get("theme") || "dark";
    const openTab = params.get("openTab") || "";

    const notes = ${JSON.stringify(notes)};
    const presets = ${JSON.stringify(presets)};
    const customTextures = ${JSON.stringify(customTextures)};
    const settings = {
      globalLightweightMode: false,
      minimizeToTray: true,
      autoCategorizeProgram: true,
      contextAutoSurface: true,
      excludedApps: ["explorer.exe", "ShellExperienceHost.exe", "SearchHost.exe"],
      autoLockMinutes: 15,
      dockViewMode: "masonry",
      hotkeys: {
        newNote: "Ctrl+Alt+N",
        toggleDock: "Ctrl+Alt+D",
        toggleLightweight: "Ctrl+Alt+L",
        toggleAllNotes: "Ctrl+Alt+H",
        lockVault: "Ctrl+Alt+Shift+L"
      },
      compressImagesToWebp: true,
      webpQuality: 0.85,
      googleClientId: "",
      googleClientSecret: "",
      showNotesInTaskbar: true,
      authBrokerUrl: "https://stickydock.kedhrin.com",
      localSyncFolder: "C:\\\\Users\\\\Demo\\\\OneDrive\\\\StickyDock",
      autoSyncLocalFolder: true,
      appTheme: theme
    };

    const callbacks = new Map();
    let cbId = 1;
    let evId = 1;

    window.__TAURI_EVENT_PLUGIN_INTERNALS__ = {
      unregisterListener: function() {}
    };

    window.__TAURI_INTERNALS__ = {
      transformCallback: function(fn) {
        const id = cbId++;
        callbacks.set(id, fn);
        return id;
      },
      invoke: async function(cmd, args) {
        args = args || {};
        switch (cmd) {
          case "plugin:event|listen":
            return evId++;
          case "plugin:event|unlisten":
          case "plugin:event|emit":
          case "plugin:event|emit_to":
          case "set_note_editing_state":
            return null;
          case "get_vault_status":
            return {
              encrypted: true,
              isLocked: false,
              hasPasswordSlot: true,
              hasPasskeySlot: true,
              passkeyKind: "webauthn_prf",
              hasRecoveryPhraseSlot: true,
              hasGoogleRecoverySlot: true,
              authCapabilities: { webauthnApiVersion: 4, windowsHelloAvailable: true },
              dbHeaderEncrypted: true,
              dbPathDisplay: "C:\\\\Users\\\\Demo\\\\AppData\\\\Roaming\\\\com.stickydock.desktop\\\\stickydock.db"
            };
          case "get_settings":
            return settings;
          case "save_settings":
            Object.assign(settings, args.settings || {});
            return settings;
          case "list_notes": {
            const f = (args.filter) || {};
            const q = (f.query || "").trim().toLowerCase();
            return notes.filter((n) => {
              if (f.pinnedOnly && !n.isPinned) return false;
              if (f.colorHex && n.colorHex.toLowerCase() !== f.colorHex.toLowerCase()) return false;
              if (f.appExe && (n.appExe || "").toLowerCase() !== f.appExe.toLowerCase()) return false;
              if (f.mirroredOnly && !n.linkedDocId) return false;
              if (f.tag && !n.tags.includes(f.tag)) return false;
              if (q && !(n.title + " " + n.plainText + " " + n.tags.join(" ")).toLowerCase().includes(q)) return false;
              return true;
            });
          }
          case "get_note":
            return notes.find((n) => n.id === args.noteId) || notes[0];
          case "get_note_window_state": {
            const found = notes.find((n) => n.id === args.noteId);
            return (found && found.windowState) || notes[0].windowState;
          }
          case "list_distinct_filters":
            return {
              colors: Array.from(new Set(notes.map((n) => n.colorHex))),
              tags: ["art", "cli", "dev", "hlsl", "ideas", "lighting", "materials", "qa", "release", "shaders", "sprint", "team", "terrain", "ue5"],
              programs: [
                { exe: "Blender.exe", friendlyName: "Blender" },
                { exe: "UnrealEditor.exe", friendlyName: "Unreal Editor" },
                { exe: "Code.exe", friendlyName: "VS Code" },
                { exe: "WindowsTerminal.exe", friendlyName: "Windows Terminal" }
              ]
            };
          case "list_theme_presets":
            return presets;
          case "list_custom_textures":
            return customTextures;
          case "get_system_status":
            return {
              cipherVersion: "4.6.1 community",
              journalMode: "wal",
              noteCount: notes.length,
              openWindowCount: 2,
              pendingSyncCount: 0,
              isEncryptedVault: true
            };
          case "get_last_active_program":
            return {
              exe: "UnrealEditor.exe",
              friendlyName: "Unreal Editor",
              windowTitle: "CliffPass_Main - Unreal Editor",
              updatedAt: ${now}
            };
          case "get_google_auth_status":
            return {
              signedIn: true,
              email: "demo@example.com",
              hasClientId: true,
              hasBuiltinClient: false,
              hasAuthBroker: true,
              ready: true
            };
          case "get_app_version":
            return "1.0.0";
          case "list_system_fonts":
            return ["Segoe UI", "Segoe UI Variable", "Consolas", "Cascadia Code", "Georgia", "Arial", "system-ui"];
          case "check_for_update":
            return { available: false, version: null, currentVersion: "1.0.0", notes: null };
          case "update_note": {
            const idx = notes.findIndex((n) => n.id === args.noteId);
            if (idx >= 0) Object.assign(notes[idx], args.patch || {});
            return notes[Math.max(0, idx)];
          }
          default:
            return null;
        }
      }
    };

    if (openTab === "texture") {
      setTimeout(() => {
        const palBtn = document.querySelector('button[title="Color, Textures & Theme Presets"]');
        if (palBtn) {
          palBtn.click();
          setTimeout(() => {
            const texBtn = Array.from(document.querySelectorAll("button")).find(
              (b) => b.textContent && b.textContent.trim() === "Texture"
            );
            if (texBtn) texBtn.click();
          }, 150);
        }
      }, 900);
    }
  })();
  </script>`;
}

function startServer() {
  const mockScript = buildMockTauriScript();
  const rawHtml = fs.readFileSync(path.join(distDir, "index.html"), "utf8");
  const injectedHtml = rawHtml.replace("<script type=\"module\"", `${mockScript}\n    <script type="module"`);

  const server = http.createServer((req, res) => {
    const reqUrl = new URL(req.url || "/", "http://127.0.0.1");
    const pathname = reqUrl.pathname;

    if (pathname === "/" || pathname === "/index.html") {
      res.writeHead(200, { "Content-Type": "text/html; charset=utf-8" });
      res.end(injectedHtml);
      return;
    }

    if (pathname === `/__demo_media__/${ROCK_SHA}`) {
      const buf = fs.readFileSync(ROCK_IMG_PATH);
      res.writeHead(200, { "Content-Type": "image/jpeg" });
      res.end(buf);
      return;
    }

    if (pathname === `/__demo_media__/${TERRAIN_SHA}`) {
      const buf = fs.readFileSync(TERRAIN_TEX_PATH);
      res.writeHead(200, { "Content-Type": "image/png" });
      res.end(buf);
      return;
    }

    const safeRel = path.normalize(pathname).replace(/^(\.\.[/\\])+/, "");
    const filePath = path.join(distDir, safeRel);
    if (filePath.startsWith(distDir) && fs.existsSync(filePath) && fs.statSync(filePath).isFile()) {
      const ext = path.extname(filePath).toLowerCase();
      if (ext === ".js") {
        let code = fs.readFileSync(filePath, "utf8");
        code = code.replaceAll("http://sdmedia.localhost/", "/__demo_media__/");
        res.writeHead(200, { "Content-Type": "application/javascript; charset=utf-8" });
        res.end(code);
        return;
      }
      res.writeHead(200, { "Content-Type": MIME_TYPES[ext] || "application/octet-stream" });
      res.end(fs.readFileSync(filePath));
      return;
    }

    res.writeHead(404);
    res.end("Not found");
  });

  return new Promise((resolve) => {
    server.listen(0, "127.0.0.1", () => {
      const addr = server.address();
      resolve({ server, port: addr.port });
    });
  });
}

async function captureWithCdp(browser, shots) {
  const tmpProfile = fs.mkdtempSync(path.join(os.tmpdir(), "stickydock-shot-"));
  const dapFile = path.join(tmpProfile, "DevToolsActivePort");
  const child = spawn(
    browser,
    [
      "--headless=new",
      "--disable-gpu",
      "--remote-debugging-port=0",
      "--no-first-run",
      "--no-default-browser-check",
      `--user-data-dir=${tmpProfile}`,
      "--window-size=1280,820",
      "about:blank",
    ],
    { stdio: "ignore", detached: false },
  );

  const cleanup = () => {
    if (process.platform === "win32" && child.pid) {
      try {
        execFileSync("taskkill", ["/PID", String(child.pid), "/T", "/F"], { stdio: "ignore" });
      } catch {
        // ignore
      }
    } else {
      try {
        child.kill();
      } catch {
        // ignore
      }
    }
    setTimeout(() => {
      try {
        fs.rmSync(tmpProfile, { recursive: true, force: true });
      } catch {
        // ignore
      }
    }, 300);
  };

  try {
    let port = null;
    const deadline = Date.now() + 15000;
    while (Date.now() < deadline) {
      if (fs.existsSync(dapFile)) {
        const lines = fs.readFileSync(dapFile, "utf8").trim().split(/\r?\n/);
        if (lines[0] && /^\d+$/.test(lines[0].trim())) {
          port = lines[0].trim();
          break;
        }
      }
      await new Promise((r) => setTimeout(r, 100));
    }
    if (!port) {
      throw new Error("Timed out waiting for headless DevToolsActivePort.");
    }

    const pagesRes = await fetch(`http://127.0.0.1:${port}/json/list`);
    const targets = await pagesRes.json();
    let pageTarget = targets.find((t) => t.type === "page");
    if (!pageTarget) {
      const newRes = await fetch(`http://127.0.0.1:${port}/json/new?about:blank`, {
        method: "PUT",
      });
      pageTarget = await newRes.json();
    }

    const ws = new WebSocket(pageTarget.webSocketDebuggerUrl);
    await new Promise((res, rej) => {
      ws.addEventListener("open", res, { once: true });
      ws.addEventListener("error", rej, { once: true });
    });

    let nextId = 1;
    const pending = new Map();
    ws.addEventListener("message", (ev) => {
      const msg = JSON.parse(String(ev.data));
      if (msg.id && pending.has(msg.id)) {
        const { res, rej } = pending.get(msg.id);
        pending.delete(msg.id);
        if (msg.error) rej(new Error(msg.error.message));
        else res(msg.result);
      }
    });
    const sendCdp = (method, params = {}) =>
      new Promise((res, rej) => {
        const id = nextId++;
        pending.set(id, { res, rej });
        ws.send(JSON.stringify({ id, method, params }));
      });

    await sendCdp("Page.enable");
    await sendCdp("Runtime.enable");

    for (const s of shots) {
      await sendCdp("Emulation.setDeviceMetricsOverride", {
        width: s.w,
        height: s.h,
        deviceScaleFactor: 1.5,
        mobile: false,
      });
      await sendCdp("Page.navigate", { url: s.url });
      await new Promise((r) => setTimeout(r, 1200));
      await sendCdp("Runtime.evaluate", {
        awaitPromise: true,
        expression: `(async () => {
          if (document.fonts && document.fonts.ready) await document.fonts.ready;
          const start = Date.now();
          while (Date.now() - start < 4000) {
            const imgs = Array.from(document.querySelectorAll("img"));
            const allReady = imgs.every((img) => img.complete && img.naturalWidth > 0);
            if (allReady && document.body && document.body.innerText.trim().length > 10) break;
            await new Promise((r) => setTimeout(r, 80));
          }
          await new Promise((r) => setTimeout(r, ${s.extraWait || 350}));
        })()`,
      });
      const shotRes = await sendCdp("Page.captureScreenshot", { format: "png" });
      const outFile = path.join(outDir, s.name);
      fs.writeFileSync(outFile, Buffer.from(shotRes.data, "base64"));
      console.log(`Captured ${s.name} (${Math.round(fs.statSync(outFile).size / 1024)} KB)`);
    }

    ws.close();
  } finally {
    cleanup();
  }
}

async function main() {
  if (!fs.existsSync(distDir)) {
    throw new Error("dist/ is missing. Run `npm run build` first.");
  }
  if (!ROCK_IMG_PATH || !fs.existsSync(ROCK_IMG_PATH)) {
    throw new Error("Set DEMO_ROCK_IMG to a valid JPEG image path.");
  }
  if (!TERRAIN_TEX_PATH || !fs.existsSync(TERRAIN_TEX_PATH)) {
    throw new Error("Set DEMO_TERRAIN_TEX to a valid PNG texture path.");
  }

  fs.mkdirSync(outDir, { recursive: true });
  const browser = findBrowser();
  const { server, port } = await startServer();

  try {
    const base = `http://127.0.0.1:${port}`;
    const shots = [
      {
        name: "dock-hub-dark.png",
        url: `${base}/?theme=dark#/dock`,
        w: 1280,
        h: 820,
        extraWait: 400,
      },
      {
        name: "dock-hub-light.png",
        url: `${base}/?theme=light#/dock`,
        w: 1280,
        h: 820,
        extraWait: 400,
      },
      {
        name: "floating-note-rich.png",
        url: `${base}/?theme=dark#/note/note-basalt`,
        w: 480,
        h: 720,
        extraWait: 500,
      },
      {
        name: "floating-note-textures.png",
        url: `${base}/?theme=dark&openTab=texture#/note/note-basalt`,
        w: 500,
        h: 650,
        extraWait: 1350,
      },
    ];

    await captureWithCdp(browser, shots);
  } finally {
    server.close();
  }
}

main().catch((err) => {
  console.error(err);
  process.exit(1);
});
