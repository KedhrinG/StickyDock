<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import {
    AlertTriangle,
    AppWindow,
    Feather,
    FileText,
    Hash,
    Plus,
    Smile,
    Trash,
    Trash2,
    X,
  } from "lucide-svelte";
  import { api } from "../lib/api/tauri";
  import type {
    ActiveProgramInfo,
    CustomTexture,
    LocalWindowState,
    Note,
    ThemePreset,
    ZLayer,
  } from "../lib/api/types";
  import { hexToRgb } from "../lib/utils/color";
  import { getContrastPalette } from "../lib/utils/contrast";
  import { getTextureStyle, parseTextureSpec } from "../lib/utils/textures";
  import { searchEmojis, type NotoEmojiEntry } from "../lib/emoji/notoData";
  import StickyTitlebar from "../lib/components/StickyTitlebar.svelte";
  import RichNoteEditor from "../lib/components/RichNoteEditor.svelte";
  import NotoEmojiPicker from "../lib/components/NotoEmojiPicker.svelte";
  import EmojiAutocomplete from "../lib/components/EmojiAutocomplete.svelte";
  import ConflictModal from "../lib/components/ConflictModal.svelte";
  import GoogleDocModal from "../lib/components/GoogleDocModal.svelte";

  interface Props {
    noteId: string;
  }

  let { noteId }: Props = $props();

  let note = $state<Note | null>(null);
  let windowState = $state<LocalWindowState | null>(null);
  let presets = $state<ThemePreset[]>([]);
  let customTextures = $state<CustomTexture[]>([]);
  let globalLightweight = $state(false);
  let compressImagesToWebp = $state(true);
  let webpQuality = $state(0.85);
  let newTagInput = $state("");
  let addingTag = $state(false);
  let showProgramMenu = $state(false);
  let showConflictModal = $state(false);
  let showGoogleDocModal = $state(false);
  let lastProgram = $state<ActiveProgramInfo | null>(null);
  let friendlyNameDraft = $state("");
  let confirmFlatten = $state(false);
  let confirmDelete = $state(false);
  let deleting = $state(false);
  let saveStatus = $state<"idle" | "saving" | "saved" | "error">("idle");
  let savedResetTimer: ReturnType<typeof setTimeout> | undefined;
  let inFlightSaves = 0;
  let showLiteEmojiPicker = $state(false);
  let liteTextareaEl = $state<HTMLTextAreaElement | null>(null);
  let liteAcMatches = $state<NotoEmojiEntry[]>([]);
  let liteAcIndex = $state(0);
  let liteAcRange = $state<{ start: number; end: number } | null>(null);

  let saveTimer: ReturnType<typeof setTimeout> | undefined;
  let pendingPatch: Record<string, unknown> = {};
  let pendingMediaHashes: string[] | null = null;
  const unlisteners: Array<() => void> = [];

  const GLOBAL_TOOLBAR_KEY = "stickydock:formatToolbarOpen";
  const noteToolbarKey = (id: string) => `stickydock:formatToolbarOpen:${id}`;

  function loadInitialToolbarOpen(id: string): boolean {
    try {
      const perNote = localStorage.getItem(noteToolbarKey(id));
      if (perNote !== null) return perNote === "1";
      const globalPref = localStorage.getItem(GLOBAL_TOOLBAR_KEY);
      if (globalPref !== null) return globalPref === "1";
    } catch {
      // ignore storage failures
    }
    return false;
  }

  let autoHideFormatToolbar = $state(true);
  let showFormatToolbar = $state(false);
  let nativePickerActive = false;
  let blurAutoHideTimer: ReturnType<typeof setTimeout> | undefined;
  let nativePickerResetTimer: ReturnType<typeof setTimeout> | undefined;

  const palette = $derived(getContrastPalette(note?.colorHex ?? "#FEF08A"));
  const noteBgColor = $derived.by(() => {
    const hex = note?.colorHex ?? "#FEF08A";
    const op = note?.opacity ?? 1;
    if (op >= 0.999) return hex;
    const { r, g, b } = hexToRgb(hex);
    return `rgba(${r}, ${g}, ${b}, ${op})`;
  });
  const isRolledUp = $derived(Boolean(windowState?.isRolledUp));
  const zLayer = $derived<ZLayer>(windowState?.zLayer ?? "normal");
  const effectiveLightweight = $derived(
    globalLightweight || Boolean(note?.isLightweight),
  );
  const texSpec = $derived(parseTextureSpec(note?.textureId));
  const textureStyle = $derived(
    getTextureStyle(
      note?.textureId,
      palette.isDark,
      customTextures,
      effectiveLightweight,
    ),
  );
  const wordCount = $derived.by(() => {
    const text = note?.plainText.trim() ?? "";
    return text ? text.split(/\s+/).length : 0;
  });

  const formattedUpdated = $derived.by(() => {
    if (!note) return "";
    const d = new Date(note.updatedAt * 1000);
    const now = new Date();
    const sameDay =
      d.getFullYear() === now.getFullYear() &&
      d.getMonth() === now.getMonth() &&
      d.getDate() === now.getDate();
    if (sameDay) {
      return d.toLocaleTimeString(undefined, { hour: "numeric", minute: "2-digit" });
    }
    return d.toLocaleDateString(undefined, { month: "short", day: "numeric" });
  });

  const fullUpdatedTooltip = $derived.by(() => {
    if (!note) return "";
    return `Updated ${new Date(note.updatedAt * 1000).toLocaleString()} · ${wordCount} words`;
  });

  async function loadAll() {
    const [loadedNote, loadedWs, cfg, loadedPresets, loadedTextures, tracked] =
      await Promise.all([
        api.getNote(noteId),
        api.getNoteWindowState(noteId),
        api.getSettings(),
        api.listThemePresets(),
        api.listCustomTextures(),
        api.getLastActiveProgram(),
      ]);
    note = loadedNote;
    windowState = loadedWs;
    presets = loadedPresets;
    customTextures = loadedTextures;
    lastProgram = tracked;
    friendlyNameDraft = loadedNote.appFriendlyName ?? "";
    globalLightweight = cfg.globalLightweightMode;
    compressImagesToWebp = cfg.compressImagesToWebp;
    webpQuality = cfg.webpQuality;
    autoHideFormatToolbar = cfg.autoHideFormatToolbar;
    showFormatToolbar = loadInitialToolbarOpen(noteId);
  }

  function toggleFormatToolbar() {
    if (effectiveLightweight || isRolledUp) return;
    showFormatToolbar = !showFormatToolbar;
    try {
      const val = showFormatToolbar ? "1" : "0";
      localStorage.setItem(noteToolbarKey(noteId), val);
      localStorage.setItem(GLOBAL_TOOLBAR_KEY, val);
    } catch {
      // ignore storage failures
    }
  }

  async function handleImportTextureFile(file: File) {
    const buf = await file.arrayBuffer();
    const bytes = new Uint8Array(buf);
    let bin = "";
    for (let i = 0; i < bytes.length; i += 0x8000) {
      bin += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
    }
    const ext = file.name.split(".").pop()?.toLowerCase() || "png";
    const mime = file.type || (ext === "svg" ? "image/svg+xml" : "image/png");
    const tex = await api.importCustomTexture({
      name: file.name.replace(/\.[^.]+$/, ""),
      dataBase64: btoa(bin),
      ext,
      mimeType: mime,
    });
    customTextures = await api.listCustomTextures();
    queuePatch({ textureId: tex.id }, true);
  }

  async function flushPendingSave() {
    if (saveTimer) {
      clearTimeout(saveTimer);
      saveTimer = undefined;
    }
    const keys = Object.keys(pendingPatch);
    const hashes = pendingMediaHashes;
    pendingMediaHashes = null;
    if (keys.length === 0 && hashes === null) {
      if (note) {
        void api.setNoteEditingState(note.id, false);
      }
      return;
    }

    inFlightSaves += 1;
    saveStatus = "saving";
    try {
      if (keys.length > 0 && note) {
        const patch = { ...pendingPatch };
        pendingPatch = {};
        const saved = await api.updateNote(note.id, patch);
        if (Object.keys(pendingPatch).length === 0 && note) {
          note = {
            ...note,
            updatedAt: saved.updatedAt,
            localHash: saved.localHash,
          };
        }
      }
      if (hashes !== null && note) {
        await api.syncNoteMedia(note.id, hashes);
      }
      saveStatus = "saved";
      if (savedResetTimer) clearTimeout(savedResetTimer);
      savedResetTimer = setTimeout(() => {
        if (saveStatus === "saved" && Object.keys(pendingPatch).length === 0) {
          saveStatus = "idle";
        }
      }, 2400);
    } catch {
      saveStatus = "error";
    } finally {
      inFlightSaves = Math.max(0, inFlightSaves - 1);
      if (note && Object.keys(pendingPatch).length === 0 && inFlightSaves === 0) {
        void api.setNoteEditingState(note.id, false);
      }
    }
  }

  function queuePatch(
    patch: Record<string, unknown>,
    immediate = false,
    mediaHashes?: string[],
  ) {
    if (!note) return;
    void api.setNoteEditingState(note.id, true);
    note = { ...note, ...patch } as Note;
    pendingPatch = { ...pendingPatch, ...patch };
    if (mediaHashes !== undefined) {
      pendingMediaHashes = mediaHashes;
    }
    saveStatus = "saving";

    if (immediate) {
      void flushPendingSave();
      return;
    }

    if (saveTimer) clearTimeout(saveTimer);
    saveTimer = setTimeout(() => {
      void flushPendingSave();
    }, 320);
  }

  async function handleConfirmDeleteNote() {
    if (!note || deleting) return;
    deleting = true;
    try {
      if (saveTimer) {
        clearTimeout(saveTimer);
        saveTimer = undefined;
      }
      pendingPatch = {};
      pendingMediaHashes = null;
      try {
        localStorage.removeItem(noteToolbarKey(note.id));
      } catch {
        // ignore storage failures
      }
      await api.deleteNote(note.id);
    } finally {
      deleting = false;
    }
  }

  async function handleCycleZLayer() {
    const next: ZLayer =
      zLayer === "normal" ? "top" : zLayer === "top" ? "desktop" : "normal";
    windowState = await api.setNoteZLayer(noteId, next);
  }

  async function handleToggleRollUp() {
    await flushPendingSave();
    windowState = await api.toggleRollUp(noteId);
  }

  function handleAddTag() {
    if (!note) return;
    const cleaned = newTagInput.trim().replace(/^#/, "");
    newTagInput = "";
    addingTag = false;
    if (!cleaned) return;
    if (note.tags.some((t) => t.toLowerCase() === cleaned.toLowerCase())) return;
    queuePatch({ tags: [...note.tags, cleaned] }, true);
  }

  function handleRemoveTag(tag: string) {
    if (!note) return;
    queuePatch({ tags: note.tags.filter((t) => t !== tag) }, true);
  }

  async function handleFlatten() {
    if (!note) return;
    await flushPendingSave();
    note = await api.flattenNoteToPlainText(note.id);
    confirmFlatten = false;
  }

  function updateLiteAutocomplete(el: HTMLTextAreaElement) {
    const pos = el.selectionStart ?? 0;
    const before = el.value.slice(Math.max(0, pos - 36), pos);
    const m = before.match(/(?:^|[\s(])(:[a-zA-Z0-9_+-]{2,})$/);
    if (!m) {
      liteAcMatches = [];
      return;
    }
    const results = searchEmojis(m[1].slice(1), 8);
    if (results.length === 0) {
      liteAcMatches = [];
      return;
    }
    liteAcMatches = results;
    liteAcIndex = 0;
    liteAcRange = { start: pos - m[1].length, end: pos };
  }

  function insertLiteEmoji(char: string) {
    if (!note) return;
    showLiteEmojiPicker = false;
    const el = liteTextareaEl;
    const current = note.plainText;
    if (!el) {
      queuePatch({ plainText: current + char, preserveRich: true });
      return;
    }
    const start = liteAcRange ? liteAcRange.start : (el.selectionStart ?? current.length);
    const end = liteAcRange ? liteAcRange.end : (el.selectionEnd ?? current.length);
    const next = current.slice(0, start) + char + current.slice(end);
    const cursor = start + char.length;
    liteAcMatches = [];
    liteAcRange = null;
    queuePatch({ plainText: next, preserveRich: true });
    requestAnimationFrame(() => {
      el.focus();
      el.setSelectionRange(cursor, cursor);
    });
  }

  onMount(async () => {
    await loadAll();

    const onBlur = () => {
      void flushPendingSave();
      if (!autoHideFormatToolbar || !showFormatToolbar || nativePickerActive) return;
      const active = document.activeElement;
      if (
        active instanceof HTMLSelectElement ||
        (active instanceof HTMLInputElement &&
          (active.type === "color" || active.type === "file"))
      ) {
        return;
      }
      if (blurAutoHideTimer) clearTimeout(blurAutoHideTimer);
      blurAutoHideTimer = setTimeout(() => {
        blurAutoHideTimer = undefined;
        if (!document.hasFocus() && autoHideFormatToolbar && showFormatToolbar && !nativePickerActive) {
          showFormatToolbar = false;
          try {
            localStorage.setItem(noteToolbarKey(noteId), "0");
          } catch {
            // ignore storage failures
          }
        }
      }, 120);
    };

    const onFocus = () => {
      if (blurAutoHideTimer) {
        clearTimeout(blurAutoHideTimer);
        blurAutoHideTimer = undefined;
      }
      if (nativePickerActive) {
        if (nativePickerResetTimer) clearTimeout(nativePickerResetTimer);
        nativePickerResetTimer = setTimeout(() => {
          nativePickerResetTimer = undefined;
          nativePickerActive = false;
        }, 150);
      }
    };

    const onKeyDown = (e: KeyboardEvent) => {
      if (
        (e.ctrlKey || e.metaKey) &&
        e.shiftKey &&
        !e.altKey &&
        e.key.toLowerCase() === "f"
      ) {
        if (!isRolledUp && !effectiveLightweight) {
          e.preventDefault();
          toggleFormatToolbar();
        }
      }
    };

    window.addEventListener("blur", onBlur);
    window.addEventListener("focus", onFocus);
    window.addEventListener("keydown", onKeyDown);

    unlisteners.push(
      () => window.removeEventListener("blur", onBlur),
      () => window.removeEventListener("focus", onFocus),
      () => window.removeEventListener("keydown", onKeyDown),
      await api.onWindowStateChanged((ws) => {
        if (ws.noteId === noteId) {
          windowState = ws;
        }
      }),
      await api.onSettingsChanged((cfg) => {
        globalLightweight = cfg.globalLightweightMode;
        compressImagesToWebp = cfg.compressImagesToWebp;
        webpQuality = cfg.webpQuality;
        autoHideFormatToolbar = cfg.autoHideFormatToolbar;
      }),
      await api.onPresetsChanged(async () => {
        presets = await api.listThemePresets();
      }),
      await api.onTexturesChanged(async () => {
        customTextures = await api.listCustomTextures();
      }),
      await api.onForegroundChanged((info) => {
        lastProgram = info;
      }),
      await api.onNotesChanged(async (ev) => {
        if (
          (ev.noteId === noteId || ev.kind === "synced") &&
          Object.keys(pendingPatch).length === 0 &&
          inFlightSaves === 0
        ) {
          note = await api.getNote(noteId);
        }
      }),
    );
  });

  onDestroy(() => {
    if (savedResetTimer) clearTimeout(savedResetTimer);
    if (blurAutoHideTimer) clearTimeout(blurAutoHideTimer);
    if (nativePickerResetTimer) clearTimeout(nativePickerResetTimer);
    void api.setNoteEditingState(noteId, false);
    void flushPendingSave();
    for (const unlisten of unlisteners) {
      unlisten();
    }
  });
</script>

{#if note}
  <div
    style="background-color: {noteBgColor}; color: {palette.text}; border-color: {palette.border};"
    class="relative isolate flex h-full w-full flex-col overflow-hidden rounded-none border {effectiveLightweight
      ? ''
      : 'shadow-lg'}"
  >
    {#if textureStyle}
      <div
        class="pointer-events-none absolute inset-0 z-0"
        style="{textureStyle} opacity: {(texSpec.opacity / 100) * note.opacity};"
      ></div>
    {/if}
    <div class="relative z-10 flex min-h-0 flex-1 flex-col">
    <StickyTitlebar
      title={note.title}
      colorHex={note.colorHex}
      textureId={note.textureId}
      opacity={note.opacity}
      isPinned={note.isPinned}
      autoSurface={note.autoSurface}
      isLightweight={note.isLightweight}
      {isRolledUp}
      {zLayer}
      {palette}
      {presets}
      {customTextures}
      showFormatButton={!effectiveLightweight}
      formatToolbarOpen={showFormatToolbar}
      onToggleFormatToolbar={toggleFormatToolbar}
      onTitleChange={(title) => queuePatch({ title })}
      onDoubleClickBar={() => void handleToggleRollUp()}
      onDragEndSnap={() => void api.snapNoteWindow(noteId)}
      onSetZLayer={(layer) => {
        void api.setNoteZLayer(noteId, layer).then((ws) => {
          windowState = ws;
        });
      }}
      onResetPosition={() => {
        void api.resetNotePosition(noteId).then((ws) => {
          windowState = ws;
        });
      }}
      onTogglePin={() => queuePatch({ isPinned: !note?.isPinned }, true)}
      onToggleRollUp={() => void handleToggleRollUp()}
      onCloseWindow={() => {
        void flushPendingSave().then(() => api.closeNoteWindow(noteId));
      }}
      onColorChange={(colorHex) => queuePatch({ colorHex }, true)}
      onTextureChange={(textureId) => queuePatch({ textureId }, true)}
      onOpacityChange={(opacity) => queuePatch({ opacity })}
      onToggleLightweight={() => {
        confirmFlatten = false;
        queuePatch({ isLightweight: !note?.isLightweight }, true);
      }}
      onApplyPreset={(preset) =>
        queuePatch(
          {
            colorHex: preset.colorHex,
            textureId: preset.textureId,
            fontFamily: preset.fontFamily,
            fontSize: preset.fontSize,
            opacity: preset.opacity,
            themePresetId: preset.id,
            isLightweight: preset.defaultLightweight,
          },
          true,
        )}
      onSavePreset={async (presetName) => {
        if (!note) return;
        await api.saveThemePreset({
          name: presetName,
          colorHex: note.colorHex,
          textureId: note.textureId,
          fontFamily: note.fontFamily,
          fontSize: note.fontSize,
          opacity: note.opacity,
          defaultLightweight: note.isLightweight,
        });
      }}
      onImportTextureFile={handleImportTextureFile}
    />

    {#if !isRolledUp}
      {#if note.remotePendingJson}
        <div
          class="flex items-center justify-between gap-2 border-b border-amber-500/40 bg-amber-500/20 px-2.5 py-1 text-[11px] font-semibold"
        >
          <span class="flex items-center gap-1.5 truncate">
            <AlertTriangle class="h-3.5 w-3.5 shrink-0 text-amber-600" />
            <span class="truncate">
              {note.hasConflict ? "Sync conflict on Google Drive" : "Newer version on Google Drive"}
            </span>
          </span>
          <button
            type="button"
            onclick={() => (showConflictModal = true)}
            class="shrink-0 rounded bg-amber-400 px-2 py-0.5 text-[10px] font-bold text-slate-900 hover:bg-amber-300"
          >
            Review
          </button>
        </div>
      {/if}

      <div class="relative flex min-h-0 flex-1 flex-col">
        {#if effectiveLightweight}
          <!-- Super Lightweight Mode: TipTap, media & shadows completely unmounted -->
          <div
            style="border-color: {palette.border}; background-color: {palette.headerBg}; color: {palette.mutedText};"
            class="flex items-center justify-between gap-2 border-b px-2.5 py-1 text-[10px]"
          >
            <span class="flex items-center gap-1 font-medium">
              <Feather class="h-3 w-3" />
              <span>Lightweight (rich data preserved)</span>
            </span>

            <div class="flex items-center gap-1">
              <button
                type="button"
                onclick={() => (showLiteEmojiPicker = !showLiteEmojiPicker)}
                title="Insert Noto Emoji"
                class="rounded p-0.5 hover:bg-black/10"
              >
                <Smile class="h-3 w-3" />
              </button>

              {#if confirmFlatten}
                <button
                  type="button"
                  onclick={() => void handleFlatten()}
                  class="rounded bg-red-600 px-1.5 py-0.5 font-semibold text-white hover:bg-red-500"
                >
                  Confirm Flatten
                </button>
                <button
                  type="button"
                  onclick={() => (confirmFlatten = false)}
                  class="rounded px-1 py-0.5 hover:bg-black/10"
                >
                  Cancel
                </button>
              {:else}
                <button
                  type="button"
                  onclick={() => (confirmFlatten = true)}
                  title="Permanently discard rich formatting & embedded media"
                  class="inline-flex items-center gap-0.5 rounded px-1.5 py-0.5 font-medium hover:bg-black/10"
                >
                  <Trash class="h-2.5 w-2.5" />
                  <span>Flatten</span>
                </button>
              {/if}
            </div>
          </div>

          <textarea
            bind:this={liteTextareaEl}
            value={note.plainText}
            oninput={(e) => {
              updateLiteAutocomplete(e.currentTarget);
              queuePatch({
                plainText: e.currentTarget.value,
                preserveRich: true,
              });
            }}
            onkeydown={(e) => {
              if (liteAcMatches.length > 0) {
                if (e.key === "ArrowDown") {
                  e.preventDefault();
                  liteAcIndex = (liteAcIndex + 1) % liteAcMatches.length;
                } else if (e.key === "ArrowUp") {
                  e.preventDefault();
                  liteAcIndex =
                    (liteAcIndex - 1 + liteAcMatches.length) %
                    liteAcMatches.length;
                } else if (e.key === "Enter" || e.key === "Tab") {
                  e.preventDefault();
                  insertLiteEmoji(liteAcMatches[liteAcIndex].char);
                } else if (e.key === "Escape") {
                  liteAcMatches = [];
                }
              }
            }}
            placeholder="Write a plain-text note..."
            style="color: {palette.text}; caret-color: {palette.caretColor}; font-family: {note.fontFamily}; font-size: {note.fontSize}px;"
            class="w-full flex-1 resize-none bg-transparent p-3 leading-relaxed outline-none placeholder:opacity-45"
          ></textarea>

          {#if showLiteEmojiPicker}
            <div class="absolute right-2 top-8 z-40">
              <NotoEmojiPicker
                isDark={palette.isDark}
                onSelect={insertLiteEmoji}
                onClose={() => (showLiteEmojiPicker = false)}
              />
            </div>
          {/if}

          {#if liteAcMatches.length > 0}
            <div class="absolute bottom-8 left-2 z-40">
              <EmojiAutocomplete
                items={liteAcMatches}
                selectedIndex={liteAcIndex}
                isDark={palette.isDark}
                onSelect={(entry) => insertLiteEmoji(entry.char)}
              />
            </div>
          {/if}
{:else}
          <RichNoteEditor
            noteId={note.id}
            contentJson={note.contentJson}
            contentMarkdown={note.contentMarkdown}
            plainText={note.plainText}
            fontFamily={note.fontFamily}
            fontSize={note.fontSize}
            {compressImagesToWebp}
            {webpQuality}
            {palette}
            showToolbar={showFormatToolbar}
            onNativePickerActive={(active) => {
              nativePickerActive = active;
            }}
            onChange={(payload) =>
              queuePatch(
                {
                  contentJson: payload.contentJson,
                  contentMarkdown: payload.contentMarkdown,
                  plainText: payload.plainText,
                  preserveRich: false,
                },
                false,
                payload.mediaHashes,
              )}
            onStyleChange={(stylePatch) => queuePatch(stylePatch, true)}
          />
        {/if}

        <!-- Minimal Footer (Program Context, Tags + Counts) -->
        <footer
          style="border-color: {palette.border}; color: {palette.mutedText};"
          class="relative flex flex-wrap items-center justify-between gap-1.5 border-t px-2.5 py-1.5 text-[11px]"
        >
          <div class="flex min-w-0 flex-1 flex-wrap items-center gap-1">
            <button
              type="button"
              onclick={() => {
                friendlyNameDraft = note?.appFriendlyName ?? "";
                showProgramMenu = !showProgramMenu;
              }}
              title={note.appExe
                ? `Linked to ${note.appFriendlyName || note.appExe}`
                : "Link note to an active Windows program"}
              style="background-color: {note.appExe ? palette.chipBg : 'transparent'}; color: {note.appExe ? palette.text : palette.mutedText};"
              class="inline-flex max-w-[130px] items-center gap-1 truncate rounded px-1.5 py-0.5 text-[10px] font-semibold transition hover:bg-black/10"
            >
              <AppWindow class="h-2.5 w-2.5 shrink-0" />
              <span class="truncate">
                {note.appFriendlyName || note.appExe || "+ App"}
              </span>
            </button>

            {#each note.tags as tag (tag)}
              <span
                style="background-color: {palette.chipBg}; color: {palette.text};"
                class="inline-flex items-center gap-0.5 rounded px-1.5 py-0.5 text-[10px] font-medium"
              >
                #{tag}
                <button
                  type="button"
                  onclick={() => handleRemoveTag(tag)}
                  class="opacity-65 hover:opacity-100"
                >
                  <X class="h-2.5 w-2.5" />
                </button>
              </span>
            {/each}

            {#if addingTag}
              <form
                onsubmit={(e) => {
                  e.preventDefault();
                  handleAddTag();
                }}
                class="inline-flex items-center"
              >
                <input
                  type="text"
                  bind:value={newTagInput}
                  onblur={handleAddTag}
                  placeholder="tag..."
                  class="w-20 rounded border border-current/25 bg-transparent px-1 py-0.5 text-[10px] outline-none"
                />
              </form>
            {:else}
              <button
                type="button"
                onclick={() => (addingTag = true)}
                title="Add Tag"
                class="inline-flex items-center gap-0.5 rounded px-1 py-0.5 opacity-70 transition hover:bg-black/10 hover:opacity-100"
              >
                <Hash class="h-2.5 w-2.5" />
                <Plus class="h-2.5 w-2.5" />
              </button>
            {/if}
          </div>

          <div class="flex shrink-0 items-center gap-1.5">
            {#if saveStatus === "saving"}
              <span class="text-[10px] font-medium opacity-70">Saving...</span>
            {:else if saveStatus === "saved"}
              <span class="text-[10px] font-semibold text-emerald-700 dark:text-emerald-300">Saved ✓</span>
            {:else if saveStatus === "error"}
              <span class="text-[10px] font-semibold text-red-600 dark:text-red-400">Save failed</span>
            {/if}
            <button
              type="button"
              onclick={() => (showGoogleDocModal = true)}
              title={note.linkedDocUrl ? "Synced to Google Doc (click to manage/share)" : "Mirror to Google Doc"}
              class="inline-flex items-center gap-0.5 rounded px-1 py-0.5 transition hover:bg-black/10 {note.linkedDocId
                ? 'text-blue-600 dark:text-blue-400 font-semibold'
                : 'opacity-75'}"
            >
              <FileText class="h-3 w-3" />
            </button>
            <button
              type="button"
              onclick={() => (confirmDelete = !confirmDelete)}
              title="Delete Sticky Note"
              class="inline-flex items-center rounded px-1 py-0.5 opacity-75 transition hover:bg-red-500/20 hover:opacity-100"
            >
              <Trash2 class="h-3 w-3" />
            </button>
            {#if effectiveLightweight}
              <span title="Super Lightweight Mode Active" class="inline-flex items-center gap-0.5">
                <Feather class="h-3 w-3" />
              </span>
            {/if}
            <span title={fullUpdatedTooltip}>{formattedUpdated}</span>
          </div>

          {#if showProgramMenu}
            <div
              style="background-color: {palette.isDark ? '#0f172a' : '#ffffff'}; color: {palette.isDark ? '#f8fafc' : '#0f172a'}; border-color: {palette.border};"
              class="absolute bottom-8 left-2 z-40 w-60 space-y-2 rounded-xl border p-2.5 text-[11px] shadow-xl"
            >
              <div class="flex items-center justify-between font-bold">
                <span>Program Context</span>
                <button
                  type="button"
                  onclick={() => (showProgramMenu = false)}
                  class="opacity-60 hover:opacity-100"
                >
                  <X class="h-3.5 w-3.5" />
                </button>
              </div>

              {#if note.appExe}
                <div class="text-[10px] opacity-70">
                  Process: <span class="font-mono">{note.appExe}</span>
                </div>
                <form
                  onsubmit={(e) => {
                    e.preventDefault();
                    queuePatch({ appFriendlyName: friendlyNameDraft.trim() || note?.appExe }, true);
                  }}
                  class="flex gap-1"
                >
                  <input
                    type="text"
                    bind:value={friendlyNameDraft}
                    placeholder="Friendly app name"
                    class="min-w-0 flex-1 rounded border border-current/20 bg-transparent px-1.5 py-0.5 text-[11px] outline-none"
                  />
                  <button
                    type="submit"
                    class="rounded bg-amber-400 px-2 py-0.5 text-[10px] font-bold text-slate-900"
                  >
                    Rename
                  </button>
                </form>

                <label class="flex cursor-pointer items-center justify-between rounded border border-current/15 px-2 py-1">
                  <span>Auto-Surface with App</span>
                  <input
                    type="checkbox"
                    checked={note.autoSurface}
                    onchange={(e) =>
                      queuePatch({ autoSurface: e.currentTarget.checked }, true)}
                    class="accent-amber-400"
                  />
                </label>
                <p class="text-[9.5px] leading-snug opacity-65">
                  When checked, switching into {note.appFriendlyName || note.appExe} brings this note up automatically and hides it when you leave.
                </p>

                <button
                  type="button"
                  onclick={() => {
                    queuePatch(
                      { appExe: null, appFriendlyName: null, autoSurface: false },
                      true,
                    );
                    showProgramMenu = false;
                  }}
                  class="w-full rounded border border-red-500/30 py-1 text-center text-[10px] font-semibold text-red-500 hover:bg-red-500/10"
                >
                  Unlink Program
                </button>
              {:else}
                <p class="text-[10px] opacity-70">
                  Link this note to a Windows app to group it in Dock and auto-surface it when switching to that app.
                </p>
              {/if}

              {#if lastProgram}
                <button
                  type="button"
                  onclick={() => {
                    queuePatch(
                      {
                        appExe: lastProgram?.exe ?? null,
                        appFriendlyName: lastProgram?.friendlyName ?? null,
                        autoSurface: true,
                      },
                      true,
                    );
                    friendlyNameDraft = lastProgram?.friendlyName ?? "";
                  }}
                  class="w-full truncate rounded-lg bg-indigo-500/15 px-2 py-1 text-left text-[10px] font-semibold text-indigo-500 hover:bg-indigo-500/25"
                >
                  Link to {lastProgram.friendlyName} ({lastProgram.exe})
                </button>
              {/if}
            </div>
          {/if}
        </footer>
        {#if confirmDelete}
          <div class="flex items-center justify-between gap-2 border-t border-red-500/40 bg-red-600/15 px-2.5 py-1.5 text-[11px]">
            <span class="font-semibold">Delete this sticky note?</span>
            <div class="flex items-center gap-1.5">
              <button
                type="button"
                disabled={deleting}
                onclick={() => (confirmDelete = false)}
                class="rounded px-2 py-0.5 font-medium hover:bg-black/10"
              >
                Cancel
              </button>
              <button
                type="button"
                disabled={deleting}
                onclick={() => void handleConfirmDeleteNote()}
                class="rounded bg-red-600 px-2.5 py-0.5 font-semibold text-white hover:bg-red-500 disabled:opacity-50"
              >
                {deleting ? "Deleting..." : "Delete"}
              </button>
            </div>
          </div>
        {/if}
      </div>
    {/if}
    </div>
  </div>
  {#if showConflictModal}
    <ConflictModal
      {note}
      onResolved={(updated) => {
        note = updated;
        showConflictModal = false;
      }}
      onClose={() => (showConflictModal = false)}
    />
  {/if}

  {#if showGoogleDocModal}
    <GoogleDocModal
      {note}
      onNoteUpdated={(updated) => (note = updated)}
      onClose={() => (showGoogleDocModal = false)}
    />
  {/if}
{:else}
  <div class="flex h-full items-center justify-center rounded-none bg-amber-100/90 text-xs text-slate-700">
    Loading note...
  </div>
{/if}
