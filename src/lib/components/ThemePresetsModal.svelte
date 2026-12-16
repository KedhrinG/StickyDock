<script lang="ts">
  import { onMount } from "svelte";
  import {
    Check,
    Download,
    Palette,
    Plus,
    Trash2,
    Upload,
    X,
  } from "lucide-svelte";
  import { api } from "../api/tauri";
  import type { CustomTexture, ThemePreset } from "../api/types";
  import { getContrastPalette } from "../utils/contrast";
  import { getTextureStyle, PROCEDURAL_TEXTURES } from "../utils/textures";
  import { mediaUrl } from "../editor/mediaPipeline";
  import ColorPicker from "./ColorPicker.svelte";

  interface Props {
    presets: ThemePreset[];
    customTextures: CustomTexture[];
    onCreateNoteWithPreset: (preset: ThemePreset) => Promise<void>;
    onClose: () => void;
  }

  let { presets, customTextures, onCreateNoteWithPreset, onClose }: Props =
    $props();

  let editingId = $state<string | null>(null);
  let name = $state("Custom Theme");
  let colorHex = $state("#FEF08A");
  let textureId = $state("dot_grid");
  let fontFamily = $state("system-ui");
  let fontSize = $state(14);
  let opacity = $state(1.0);
  let defaultLightweight = $state(false);
  let includeBuiltinOnExport = $state(false);

  let systemFonts = $state<string[]>(["system-ui", "Segoe UI", "Consolas", "monospace"]);
  let busy = $state(false);
  let feedback = $state<{ ok: boolean; msg: string } | null>(null);
  let packFileInputEl = $state<HTMLInputElement | null>(null);
  let texFileInputEl = $state<HTMLInputElement | null>(null);

  const previewPalette = $derived(getContrastPalette(colorHex));
  const previewTexStyle = $derived(
    getTextureStyle(textureId, previewPalette.isDark, customTextures, false),
  );

  onMount(() => {
    void api.listSystemFonts().then((fonts) => {
      if (fonts.length > 0) systemFonts = fonts;
    });
  });

  function loadIntoEditor(p: ThemePreset, asDuplicate = false) {
    editingId = asDuplicate || p.isBuiltin ? null : p.id;
    name = asDuplicate || p.isBuiltin ? `${p.name} Custom` : p.name;
    colorHex = p.colorHex;
    textureId = p.textureId;
    fontFamily = p.fontFamily;
    fontSize = p.fontSize;
    opacity = p.opacity;
    defaultLightweight = p.defaultLightweight;
  }

  async function handleSavePreset() {
    feedback = null;
    busy = true;
    try {
      const saved = await api.saveThemePreset({
        id: editingId,
        name,
        colorHex,
        textureId,
        fontFamily,
        fontSize,
        opacity,
        defaultLightweight,
      });
      editingId = saved.id;
      feedback = { ok: true, msg: `Saved preset "${saved.name}".` };
    } catch (err) {
      feedback = { ok: false, msg: String(err) };
    } finally {
      busy = false;
    }
  }

  async function handleExportPack() {
    feedback = null;
    const json = await api.exportThemePack(includeBuiltinOnExport);
    const blob = new Blob([json], { type: "application/json" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = "stickydock-theme-pack.json";
    a.click();
    URL.revokeObjectURL(url);
    feedback = { ok: true, msg: "Exported stickydock-theme-pack.json." };
  }

  async function handleImportPackFile(file: File) {
    feedback = null;
    try {
      const text = await file.text();
      const imported = await api.importThemePack(text);
      feedback = {
        ok: true,
        msg: `Imported ${imported.length} preset(s) from ${file.name}.`,
      };
    } catch (err) {
      feedback = { ok: false, msg: String(err) };
    }
  }

  async function handleImportTextureFile(file: File) {
    feedback = null;
    busy = true;
    try {
      const buf = await file.arrayBuffer();
      const bytes = new Uint8Array(buf);
      let bin = "";
      for (let i = 0; i < bytes.length; i += 0x8000) {
        bin += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
      }
      const b64 = btoa(bin);
      const ext = file.name.split(".").pop()?.toLowerCase() || "png";
      const mime = file.type || (ext === "svg" ? "image/svg+xml" : "image/png");
      const baseName = file.name.replace(/\.[^.]+$/, "");
      const tex = await api.importCustomTexture({
        name: baseName,
        dataBase64: b64,
        ext,
        mimeType: mime,
      });
      textureId = tex.id;
      feedback = { ok: true, msg: `Imported texture "${tex.name}".` };
    } catch (err) {
      feedback = { ok: false, msg: String(err) };
    } finally {
      busy = false;
    }
  }
</script>

<div class="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4 backdrop-blur-xs">
  <div
    class="flex max-h-[90vh] w-full max-w-4xl flex-col overflow-hidden rounded-2xl border border-slate-200 bg-white shadow-2xl dark:border-slate-700 dark:bg-slate-900"
  >
    <!-- Header -->
    <div class="flex items-center justify-between border-b border-slate-200 px-5 py-3.5 dark:border-slate-800">
      <div class="flex items-center gap-2">
        <Palette class="h-4 w-4 text-amber-500" />
        <h2 class="text-base font-bold text-slate-900 dark:text-slate-100">
          Theme Presets & Texture Studio
        </h2>
      </div>

      <div class="flex items-center gap-2">
        <label class="flex cursor-pointer items-center gap-1.5 text-[11px] text-slate-500 dark:text-slate-400">
          <input type="checkbox" bind:checked={includeBuiltinOnExport} class="accent-amber-400" />
          <span>Include built-ins</span>
        </label>
        <button
          type="button"
          onclick={() => void handleExportPack()}
          class="flex items-center gap-1 rounded-lg border border-slate-200 px-2.5 py-1 text-xs font-medium text-slate-700 hover:bg-slate-50 dark:border-slate-700 dark:text-slate-200 dark:hover:bg-slate-800"
        >
          <Download class="h-3.5 w-3.5" />
          <span>Export .json</span>
        </button>
        <button
          type="button"
          onclick={() => packFileInputEl?.click()}
          class="flex items-center gap-1 rounded-lg border border-slate-200 px-2.5 py-1 text-xs font-medium text-slate-700 hover:bg-slate-50 dark:border-slate-700 dark:text-slate-200 dark:hover:bg-slate-800"
        >
          <Upload class="h-3.5 w-3.5" />
          <span>Import .json</span>
        </button>
        <button
          type="button"
          onclick={onClose}
          class="rounded-lg p-1 text-slate-500 hover:bg-slate-100 dark:hover:bg-slate-800"
        >
          <X class="h-4 w-4" />
        </button>
      </div>
    </div>

    <input
      bind:this={packFileInputEl}
      type="file"
      accept=".json,application/json"
      class="hidden"
      onchange={(e) => {
        const f = e.currentTarget.files?.[0];
        if (f) void handleImportPackFile(f);
        e.currentTarget.value = "";
      }}
    />

    <input
      bind:this={texFileInputEl}
      type="file"
      accept=".png,.svg,.webp,.jpg,image/png,image/svg+xml,image/webp"
      class="hidden"
      onchange={(e) => {
        const f = e.currentTarget.files?.[0];
        if (f) void handleImportTextureFile(f);
        e.currentTarget.value = "";
      }}
    />

    {#if feedback}
      <div
        class="mx-5 mt-3 flex items-center gap-2 rounded-xl border px-3 py-2 text-xs {feedback.ok
          ? 'border-emerald-500/40 bg-emerald-500/10 text-emerald-700 dark:text-emerald-300'
          : 'border-red-500/40 bg-red-500/10 text-red-700 dark:text-red-300'}"
      >
        <Check class="h-3.5 w-3.5 shrink-0" />
        <span>{feedback.msg}</span>
      </div>
    {/if}

    <div class="grid flex-1 grid-cols-1 gap-5 overflow-y-auto p-5 md:grid-cols-2">
      <!-- Left: Saved Presets & Custom Textures -->
      <div class="space-y-4">
        <div class="flex items-center justify-between">
          <h3 class="text-xs font-bold uppercase tracking-wider text-slate-500 dark:text-slate-400">
            Saved Presets ({presets.length})
          </h3>
          <button
            type="button"
            onclick={() => {
              editingId = null;
              name = "New Theme";
            }}
            class="flex items-center gap-1 rounded-lg bg-slate-100 px-2 py-1 text-[11px] font-semibold text-slate-700 hover:bg-slate-200 dark:bg-slate-800 dark:text-slate-200"
          >
            <Plus class="h-3 w-3" />
            <span>New</span>
          </button>
        </div>

        <div class="space-y-2">
          {#each presets as preset (preset.id)}
            {@const pPal = getContrastPalette(preset.colorHex)}
            {@const pTex = getTextureStyle(preset.textureId, pPal.isDark, customTextures)}
            <div
              style="background-color: {preset.colorHex}; color: {pPal.text}; border-color: {pPal.border}; {pTex}"
              class="flex items-center justify-between gap-2 rounded-xl border px-3 py-2.5"
            >
              <div class="min-w-0">
                <div class="truncate text-xs font-bold">{preset.name}</div>
                <div class="text-[10px] opacity-75">
                  {preset.colorHex} · {preset.textureId} · {Math.round(preset.opacity * 100)}%
                </div>
              </div>
              <div class="flex shrink-0 items-center gap-1">
                <button
                  type="button"
                  onclick={() => void onCreateNoteWithPreset(preset)}
                  class="rounded-md px-2 py-1 text-[10px] font-semibold transition hover:bg-black/15"
                  style="background-color: {pPal.chipBg};"
                >
                  New Note
                </button>
                <button
                  type="button"
                  onclick={() => loadIntoEditor(preset, preset.isBuiltin)}
                  class="rounded-md px-2 py-1 text-[10px] font-medium transition hover:bg-black/15"
                >
                  {preset.isBuiltin ? "Clone" : "Edit"}
                </button>
                {#if !preset.isBuiltin}
                  <button
                    type="button"
                    onclick={() => void api.deleteThemePreset(preset.id)}
                    title="Delete Preset"
                    class="rounded-md p-1 transition hover:bg-red-500/25"
                  >
                    <Trash2 class="h-3.5 w-3.5" />
                  </button>
                {/if}
              </div>
            </div>
          {/each}
        </div>

        <!-- Custom Tileable Textures -->
        <div class="space-y-2 border-t border-slate-200 pt-4 dark:border-slate-800">
          <div class="flex items-center justify-between">
            <h3 class="text-xs font-bold uppercase tracking-wider text-slate-500 dark:text-slate-400">
              Custom Tileable Textures ({customTextures.length})
            </h3>
            <button
              type="button"
              onclick={() => texFileInputEl?.click()}
              class="flex items-center gap-1 rounded-lg bg-amber-400 px-2.5 py-1 text-[11px] font-semibold text-slate-900 hover:bg-amber-300"
            >
              <Upload class="h-3 w-3" />
              <span>Import PNG / SVG</span>
            </button>
          </div>

          {#if customTextures.length === 0}
            <p class="text-xs text-slate-500 dark:text-slate-400">
              Import tileable `.png`, `.svg`, or `.webp` patterns to use on any sticky note or theme preset.
            </p>
          {:else}
            <div class="grid grid-cols-2 gap-2">
              {#each customTextures as tex (tex.id)}
                <div class="flex items-center justify-between gap-2 rounded-lg border border-slate-200 p-2 dark:border-slate-700">
                  <div class="flex min-w-0 items-center gap-2">
                    <div
                      class="h-7 w-7 shrink-0 rounded border border-black/15"
                      style="background-image: url('{mediaUrl(tex.sha256)}'); background-size: cover;"
                    ></div>
                    <span class="truncate text-xs font-medium text-slate-800 dark:text-slate-200">
                      {tex.name}
                    </span>
                  </div>
                  <button
                    type="button"
                    onclick={() => void api.deleteCustomTexture(tex.id)}
                    class="rounded p-1 text-slate-400 hover:bg-red-500/15 hover:text-red-500"
                  >
                    <Trash2 class="h-3.5 w-3.5" />
                  </button>
                </div>
              {/each}
            </div>
          {/if}
        </div>
      </div>

      <!-- Right: Preset Builder & Live Preview -->
      <div class="space-y-3 rounded-xl border border-slate-200 p-4 dark:border-slate-800">
        <h3 class="text-xs font-bold uppercase tracking-wider text-slate-500 dark:text-slate-400">
          {editingId ? "Edit Custom Preset" : "Create New Preset"}
        </h3>

        <!-- Live Preview Sticky -->
        <div
          style="background-color: {colorHex}; color: {previewPalette.text}; border-color: {previewPalette.border}; opacity: {opacity}; font-family: {fontFamily}; font-size: {fontSize}px; {previewTexStyle}"
          class="rounded-xl border p-3.5 shadow-sm transition"
        >
          <div class="mb-1 text-xs font-bold">{name || "Preset Preview"}</div>
          <p class="opacity-90">
            WCAG {previewPalette.wcagGrade} ({previewPalette.contrastRatio}:1) · {textureId}
          </p>
        </div>

        <label class="block text-xs">
          <span class="mb-1 block font-medium text-slate-600 dark:text-slate-300">Preset Name</span>
          <input
            type="text"
            bind:value={name}
            class="w-full rounded-lg border border-slate-200 bg-slate-50 px-2.5 py-1.5 text-xs dark:border-slate-700 dark:bg-slate-800 dark:text-white"
          />
        </label>

        <ColorPicker
          value={colorHex}
          isDarkSurface={true}
          onChange={(hex) => (colorHex = hex)}
        />

        <!-- Procedural + Custom Texture Selector -->
        <div>
          <span class="mb-1 block text-xs font-medium text-slate-600 dark:text-slate-300">
            Background Texture
          </span>
          <div class="grid grid-cols-3 gap-1.5 sm:grid-cols-4">
            {#each PROCEDURAL_TEXTURES as tex (tex.id)}
              {@const tStyle = getTextureStyle(tex.id, previewPalette.isDark, customTextures)}
              <button
                type="button"
                onclick={() => (textureId = tex.id)}
                style="background-color: {colorHex}; color: {previewPalette.text}; {tStyle}"
                class="rounded-lg border px-1.5 py-2 text-center text-[10px] font-semibold transition {textureId ===
                tex.id
                  ? 'ring-2 ring-amber-400'
                  : 'border-black/15 opacity-85 hover:opacity-100'}"
              >
                {tex.name}
              </button>
            {/each}
            {#each customTextures as tex (tex.id)}
              {@const tStyle = getTextureStyle(tex.id, previewPalette.isDark, customTextures)}
              <button
                type="button"
                onclick={() => (textureId = tex.id)}
                style="background-color: {colorHex}; color: {previewPalette.text}; {tStyle}"
                class="truncate rounded-lg border px-1.5 py-2 text-center text-[10px] font-semibold transition {textureId ===
                tex.id
                  ? 'ring-2 ring-amber-400'
                  : 'border-black/15 opacity-85 hover:opacity-100'}"
              >
                {tex.name}
              </button>
            {/each}
          </div>
        </div>

        <div class="grid grid-cols-2 gap-2 text-xs">
          <label class="block">
            <span class="mb-1 block font-medium text-slate-600 dark:text-slate-300">Font Family</span>
            <select
              bind:value={fontFamily}
              class="w-full rounded-lg border border-slate-200 bg-slate-50 px-2 py-1.5 text-xs dark:border-slate-700 dark:bg-slate-800 dark:text-white"
            >
              {#each systemFonts as f (f)}
                <option value={f}>{f}</option>
              {/each}
            </select>
          </label>
          <label class="block">
            <span class="mb-1 block font-medium text-slate-600 dark:text-slate-300">Font Size (px)</span>
            <input
              type="number"
              min="10"
              max="32"
              bind:value={fontSize}
              class="w-full rounded-lg border border-slate-200 bg-slate-50 px-2.5 py-1.5 text-xs dark:border-slate-700 dark:bg-slate-800 dark:text-white"
            />
          </label>
        </div>

        <div class="text-xs">
          <div class="mb-1 flex justify-between font-medium text-slate-600 dark:text-slate-300">
            <span>Opacity</span>
            <span>{Math.round(opacity * 100)}%</span>
          </div>
          <input
            type="range"
            min="0.2"
            max="1"
            step="0.05"
            bind:value={opacity}
            class="w-full accent-amber-400"
          />
        </div>

        <label class="flex cursor-pointer items-center gap-2 text-xs text-slate-700 dark:text-slate-300">
          <input type="checkbox" bind:checked={defaultLightweight} class="accent-amber-400" />
          <span>Default to Super Lightweight Mode</span>
        </label>

        <button
          type="button"
          disabled={busy || !name.trim()}
          onclick={() => void handleSavePreset()}
          class="w-full rounded-xl bg-amber-400 py-2 text-xs font-bold text-slate-900 hover:bg-amber-300 disabled:opacity-50"
        >
          {editingId ? "Update Preset" : "Save Preset"}
        </button>
      </div>
    </div>
  </div>
</div>
