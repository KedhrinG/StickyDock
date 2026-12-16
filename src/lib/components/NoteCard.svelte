<script lang="ts">
  import {
    AlertTriangle,
    Copy,
    ExternalLink,
    Feather,
    FileText,
    Pin,
    RotateCcw,
    Trash2,
  } from "lucide-svelte";
  import type { CustomTexture, NoteWithWindowState } from "../api/types";
  import { tiptapDocToSafePreviewHtml } from "../editor/markdown";
  import { getContrastPalette } from "../utils/contrast";
  import { getTextureStyle, parseTextureSpec } from "../utils/textures";

  interface Props {
    note: NoteWithWindowState;
    viewMode: "masonry" | "list";
    globalLightweight: boolean;
    customTextures: CustomTexture[];
    onOpen: (id: string) => void;
    onTogglePin: (note: NoteWithWindowState) => void;
    onToggleAutoSurface?: (note: NoteWithWindowState) => void;
    onResetPosition?: (id: string) => void;
    onDuplicate: (id: string) => void;
    onDelete: (id: string) => void;
    onReviewConflict?: (note: NoteWithWindowState) => void;
  }

  let {
    note,
    viewMode,
    globalLightweight,
    customTextures,
    onOpen,
    onTogglePin,
    onToggleAutoSurface,
    onResetPosition,
    onDuplicate,
    onDelete,
    onReviewConflict,
  }: Props = $props();

  const palette = $derived(getContrastPalette(note.colorHex));
  const isLightweight = $derived(globalLightweight || note.isLightweight);
  const texSpec = $derived(parseTextureSpec(note.textureId));
  const textureStyle = $derived(
    getTextureStyle(
      note.textureId,
      palette.isDark,
      customTextures,
      isLightweight,
    ),
  );
  const isOpenFloating = $derived(Boolean(note.windowState?.isOpen));

  const previewText = $derived.by(() => {
    const body = note.plainText.trim();
    if (!body) return "Empty note — click to pop out & start typing";
    return body.length > 260 ? body.slice(0, 260) + "…" : body;
  });

  const richPreviewHtml = $derived.by(() => {
    if (isLightweight) return "";
    if (!note.plainText.trim() && !note.contentJson.includes("image") && !note.contentJson.includes("stickyVideo")) {
      return "";
    }
    return tiptapDocToSafePreviewHtml(note.contentJson, note.plainText);
  });

  const formattedTime = $derived.by(() => {
    const d = new Date(note.updatedAt * 1000);
    return d.toLocaleDateString(undefined, {
      month: "short",
      day: "numeric",
      hour: "2-digit",
      minute: "2-digit",
    });
  });
</script>

<div
  role="button"
  onclick={() => onOpen(note.id)}
  onkeydown={(e) => {
    if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      onOpen(note.id);
    }
  }}
  tabindex="0"
  style="background-color: {note.colorHex}; color: {palette.text}; border-color: {palette.border};"
  class="group relative cursor-pointer overflow-hidden rounded-2xl border shadow-xs transition duration-150 hover:-translate-y-0.5 hover:shadow-md focus:outline-none focus:ring-2 focus:ring-amber-400 {viewMode ===
  'masonry'
    ? 'mb-3.5 break-inside-avoid p-4'
    : 'flex items-center justify-between gap-4 px-4 py-3'}"
>
  {#if textureStyle}
    <div
      class="pointer-events-none absolute inset-0 z-0 rounded-2xl"
      style="{textureStyle} opacity: {texSpec.opacity / 100};"
    ></div>
  {/if}
  <div class="relative z-10 {viewMode === 'list' ? 'min-w-0 flex-1' : ''}">
    <!-- Top Meta Row -->
    <div class="mb-1.5 flex items-start justify-between gap-2">
      <div class="flex min-w-0 items-center gap-1.5">
        {#if note.isPinned}
          <Pin class="h-3.5 w-3.5 shrink-0 fill-current" />
        {/if}
        <h3 class="truncate text-sm font-bold leading-snug">
          {note.title.trim() || "Untitled Note"}
        </h3>
      </div>

      <div class="flex shrink-0 items-center gap-1">
        {#if note.hasConflict || note.remotePendingJson}
          <button
            type="button"
            onclick={(e) => {
              e.stopPropagation();
              onReviewConflict?.(note);
            }}
            title="Sync Conflict / Remote Update Available — Review"
            class="inline-flex items-center gap-0.5 rounded-full bg-amber-500 px-1.5 py-0.5 text-[10px] font-bold text-slate-950 hover:bg-amber-400"
          >
            <AlertTriangle class="h-2.5 w-2.5" />
            <span>Conflict</span>
          </button>
        {/if}
        {#if note.linkedDocId}
          <span title="Mirrored to Google Docs" class="opacity-80">
            <FileText class="h-3 w-3" />
          </span>
        {/if}
        {#if note.windowState?.zLayer === "desktop"}
          <span
            title="Pinned to Desktop — click note to bring to front"
            class="rounded-full px-1.5 py-0.5 text-[10px] font-semibold"
            style="background-color: {palette.chipBg};"
          >
            Desktop
          </span>
        {:else if isOpenFloating}
          <span
            class="rounded-full px-1.5 py-0.5 text-[10px] font-semibold"
            style="background-color: {palette.chipBg};"
          >
            Open
          </span>
        {/if}
        {#if globalLightweight || note.isLightweight}
          <span title="Super Lightweight Mode" class="opacity-75">
            <Feather class="h-3 w-3" />
          </span>
        {/if}
      </div>
    </div>

    <!-- Body Preview (Rich HTML when Rich Mode active; Pure Plaintext in Lightweight Mode) -->
    {#if richPreviewHtml && viewMode === "masonry"}
      <div
        class="sticky-card-prose max-h-44 overflow-hidden break-words text-[13px] leading-relaxed"
        style="color: {palette.text}; font-family: {note.fontFamily};"
      >
        {@html richPreviewHtml}
      </div>
    {:else}
      <p
        class="whitespace-pre-wrap break-words text-[13px] leading-relaxed {viewMode ===
        'list'
          ? 'line-clamp-1'
          : ''}"
        style="color: {note.plainText.trim() ? palette.text : palette.mutedText}; font-family: {note.fontFamily};"
      >
        {previewText}
      </p>
    {/if}

    <!-- Tags & Program Badge -->
    {#if note.tags.length > 0 || note.appFriendlyName}
      <div class="mt-2.5 flex flex-wrap items-center gap-1.5">
        {#if note.appFriendlyName || note.appExe}
          <span
            class="rounded-md px-1.5 py-0.5 text-[10px] font-semibold"
            style="background-color: {palette.chipBg};"
          >
            {note.appFriendlyName || note.appExe}
          </span>
          {#if onToggleAutoSurface}
            <button
              type="button"
              onclick={(e) => {
                e.stopPropagation();
                onToggleAutoSurface(note);
              }}
              title={note.autoSurface
                ? "Auto-Surface is ON (click to turn OFF)"
                : "Auto-Surface is OFF (click to turn ON)"}
              class="rounded-md px-1.5 py-0.5 text-[10px] font-semibold transition {note.autoSurface
                ? 'bg-amber-400 text-slate-900 hover:bg-amber-300'
                : 'opacity-70 hover:opacity-100'}"
              style={note.autoSurface ? "" : `background-color: ${palette.chipBg};`}
            >
              Auto-Surface: {note.autoSurface ? "ON" : "OFF"}
            </button>
          {/if}
        {/if}
        {#each note.tags as tag (tag)}
          <span
            class="rounded-md px-1.5 py-0.5 text-[10px] font-medium"
            style="background-color: {palette.chipBg};"
          >
            #{tag}
          </span>
        {/each}
      </div>
    {/if}
  </div>

  <!-- Footer / Hover Actions -->
  <div
    class="relative z-10 flex items-center justify-between gap-2 {viewMode === 'masonry'
      ? 'mt-3 pt-2 border-t'
      : 'shrink-0'}"
    style={viewMode === "masonry" ? `border-color: ${palette.border};` : ""}
  >
    <span class="text-[11px]" style="color: {palette.mutedText};">
      {formattedTime}
    </span>

    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div
      class="flex items-center gap-0.5 opacity-80 transition group-hover:opacity-100"
      onclick={(e) => e.stopPropagation()}
      onkeydown={(e) => e.stopPropagation()}
    >
      <button
        type="button"
        onclick={() => onOpen(note.id)}
        title="Pop Out / Focus Window"
        class="rounded-lg p-1.5 transition hover:bg-black/10"
      >
        <ExternalLink class="h-3.5 w-3.5" />
      </button>
      {#if onResetPosition}
        <button
          type="button"
          onclick={() => onResetPosition(note.id)}
          title="Reset Window Position to Primary Screen"
          class="rounded-lg p-1.5 transition hover:bg-black/10"
        >
          <RotateCcw class="h-3.5 w-3.5" />
        </button>
      {/if}
      <button
        type="button"
        onclick={() => onTogglePin(note)}
        title={note.isPinned ? "Unpin Note" : "Pin Note"}
        class="rounded-lg p-1.5 transition hover:bg-black/10"
      >
        <Pin class="h-3.5 w-3.5 {note.isPinned ? 'fill-current' : ''}" />
      </button>
      <button
        type="button"
        onclick={() => onDuplicate(note.id)}
        title="Duplicate Note"
        class="rounded-lg p-1.5 transition hover:bg-black/10"
      >
        <Copy class="h-3.5 w-3.5" />
      </button>
      <button
        type="button"
        onclick={() => onDelete(note.id)}
        title="Delete Note"
        class="rounded-lg p-1.5 transition hover:bg-red-500/20"
      >
        <Trash2 class="h-3.5 w-3.5" />
      </button>
    </div>
  </div>
</div>
