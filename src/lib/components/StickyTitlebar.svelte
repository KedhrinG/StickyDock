<script lang="ts">
  import {
    ALargeSmall,
    ArrowUpToLine,
    ChevronDown,
    ChevronUp,
    Feather,
    GripHorizontal,
    Layers,
    MonitorDown,
    Palette,
    Pin,
    RotateCcw,
    Upload,
    X,
  } from "lucide-svelte";
  import type { CustomTexture, ThemePreset, ZLayer } from "../api/types";
  import type { ContrastPalette } from "../utils/contrast";
  import {
    buildTextureSpec,
    getTextureStyle,
    parseTextureSpec,
    PROCEDURAL_TEXTURES,
    type TextureFitMode,
  } from "../utils/textures";
  import ColorPicker from "./ColorPicker.svelte";

  interface Props {
    title: string;
    colorHex: string;
    textureId: string;
    opacity: number;
    isPinned: boolean;
    autoSurface?: boolean;
    isLightweight: boolean;
    isRolledUp: boolean;
    zLayer: ZLayer;
    palette: ContrastPalette;
    presets: ThemePreset[];
    customTextures: CustomTexture[];
    showFormatButton?: boolean;
    formatToolbarOpen?: boolean;
    onToggleFormatToolbar?: () => void;
    onTitleChange: (title: string) => void;
    onDoubleClickBar: () => void;
    onDragEndSnap: () => void;
    onSetZLayer: (layer: ZLayer) => void;
    onResetPosition: () => void;
    onTogglePin: () => void;
    onToggleRollUp: () => void;
    onCloseWindow: () => void;
    onColorChange: (hex: string) => void;
    onTextureChange: (textureId: string) => void;
    onOpacityChange: (opacity: number) => void;
    onToggleLightweight: () => void;
    onApplyPreset: (preset: ThemePreset) => void;
    onSavePreset: (name: string) => Promise<void>;
    onImportTextureFile: (file: File) => Promise<void>;
  }

  let {
    title,
    colorHex,
    textureId,
    opacity,
    isPinned,
    autoSurface = false,
    isLightweight,
    isRolledUp,
    zLayer,
    palette,
    presets,
    customTextures,
    showFormatButton = false,
    formatToolbarOpen = false,
    onToggleFormatToolbar,
    onTitleChange,
    onDoubleClickBar,
    onDragEndSnap,
    onSetZLayer,
    onResetPosition,
    onTogglePin,
    onToggleRollUp,
    onCloseWindow,
    onColorChange,
    onTextureChange,
    onOpacityChange,
    onToggleLightweight,
    onApplyPreset,
    onSavePreset,
    onImportTextureFile,
  }: Props = $props();

  let showStyleMenu = $state(false);
  let showZMenu = $state(false);
  let styleTab = $state<"color" | "texture" | "presets">("color");
  let newPresetName = $state("");
  let texInputEl = $state<HTMLInputElement | null>(null);

  const texSpec = $derived(parseTextureSpec(textureId));

  const zLayerLabel = $derived(
    zLayer === "top"
      ? "Layer: Always on Top"
      : zLayer === "desktop"
        ? "Layer: Pinned to Desktop (behind windows)"
        : "Layer: Normal Window",
  );

  function updateTextureBase(baseId: string) {
    if (baseId === "none") {
      onTextureChange("none");
      return;
    }
    onTextureChange(buildTextureSpec(baseId, texSpec.mode, texSpec.scale, texSpec.opacity));
  }

  function updateTextureMode(mode: TextureFitMode) {
    if (texSpec.baseId === "none") return;
    onTextureChange(buildTextureSpec(texSpec.baseId, mode, texSpec.scale, texSpec.opacity));
  }

  function updateTextureScale(scale: number) {
    if (texSpec.baseId === "none") return;
    onTextureChange(buildTextureSpec(texSpec.baseId, texSpec.mode, scale, texSpec.opacity));
  }

  function updateTextureOpacity(nextOpacity: number) {
    if (texSpec.baseId === "none") return;
    onTextureChange(buildTextureSpec(texSpec.baseId, texSpec.mode, texSpec.scale, nextOpacity));
  }

  async function submitSavePreset() {
    const trimmed = newPresetName.trim();
    if (!trimmed) return;
    newPresetName = "";
    await onSavePreset(trimmed);
  }
</script>

<div class="relative shrink-0 select-none">
  <!-- Dedicated Drag Bar Strip (cleanly separated from Title Input) -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <header
    data-tauri-drag-region
    ondblclick={onDoubleClickBar}
    onpointerup={onDragEndSnap}
    style="background-color: {palette.headerBg}; border-color: {palette.border}; color: {palette.text};"
    class="flex h-7 cursor-grab items-center justify-between gap-1 border-b px-2 active:cursor-grabbing"
  >
    <!-- Left: Grip Handle + Layer + Pin -->
    <div class="flex items-center gap-0.5">
      <div
        data-tauri-drag-region
        title="Drag here to move window · Double-click to roll up"
        class="mr-0.5 flex h-5 items-center rounded px-1 opacity-60 hover:opacity-100"
      >
        <GripHorizontal class="pointer-events-none h-3.5 w-3.5" />
      </div>

      <button
        type="button"
        onclick={() => {
          showZMenu = !showZMenu;
          showStyleMenu = false;
        }}
        title={zLayerLabel}
        class="flex h-5 items-center gap-0.5 rounded px-1 text-[10px] font-semibold transition {showZMenu
          ? 'bg-amber-400 text-slate-900'
          : 'hover:bg-black/10'}"
      >
        {#if zLayer === "top"}
          <ArrowUpToLine class="h-3 w-3" />
        {:else if zLayer === "desktop"}
          <MonitorDown class="h-3 w-3" />
        {:else}
          <Layers class="h-3 w-3 opacity-75" />
        {/if}
      </button>

      <button
        type="button"
        onclick={onTogglePin}
        title={isPinned ? "Unpin Note" : "Pin Note"}
        class="flex h-5 w-5 items-center justify-center rounded transition hover:bg-black/10"
      >
        <Pin class="h-3 w-3 {isPinned ? 'fill-current' : 'opacity-70'}" />
      </button>
    </div>

    <!-- Center Drag Zone (displays read-only title when rolled up, pure drag zone otherwise) -->
    <div
      data-tauri-drag-region
      title="Drag window · Double-click to roll up"
      class="flex min-w-0 flex-1 items-center justify-center px-2"
    >
      {#if isRolledUp}
        <span data-tauri-drag-region class="truncate text-[11px] font-semibold">
          {title.trim() || "Untitled Note"}
        </span>
      {:else}
        <span
          data-tauri-drag-region
          class="pointer-events-none h-1 w-10 rounded-full bg-current opacity-20"
        ></span>
      {/if}
    </div>

    <!-- Right: Palette, Roll-Up, Close -->
    <div class="flex items-center gap-0.5">
      <button
        type="button"
        onclick={() => {
          showStyleMenu = !showStyleMenu;
          showZMenu = false;
        }}
        title="Color, Textures & Theme Presets"
        class="flex h-5 w-5 items-center justify-center rounded transition {showStyleMenu
          ? 'bg-amber-400 text-slate-900'
          : 'hover:bg-black/10'}"
      >
        <Palette class="h-3 w-3 opacity-85" />
      </button>

      <button
        type="button"
        onclick={onToggleRollUp}
        title={isRolledUp ? "Expand Note" : "Roll Up / Shade Note"}
        class="flex h-5 w-5 items-center justify-center rounded transition hover:bg-black/10"
      >
        {#if isRolledUp}
          <ChevronDown class="h-3.5 w-3.5" />
        {:else}
          <ChevronUp class="h-3.5 w-3.5" />
        {/if}
      </button>

      <button
        type="button"
        onclick={onCloseWindow}
        title={autoSurface
          ? "Close Floating Note & turn off Auto-Surface for this app"
          : "Hide Floating Note (stays saved in Dock)"}
        class="flex h-5 w-5 items-center justify-center rounded transition hover:bg-red-500/25"
      >
        <X class="h-3 w-3" />
      </button>
    </div>
  </header>

  <!-- Separate Compact Note Title Input Row (never blocks dragging the strip above) -->
  {#if !isRolledUp}
    <div
      style="border-color: {palette.border}; color: {palette.text};"
      class="flex items-center gap-1 border-b px-2.5 py-1"
    >
      <input
        type="text"
        value={title}
        oninput={(e) => onTitleChange(e.currentTarget.value)}
        placeholder="Untitled sticky note..."
        style="color: {palette.text}; caret-color: {palette.caretColor};"
        class="min-w-0 flex-1 truncate bg-transparent text-xs font-bold outline-none placeholder:opacity-45"
      />
      {#if showFormatButton}
        <button
          type="button"
          onmousedown={(e) => e.preventDefault()}
          onclick={() => onToggleFormatToolbar?.()}
          aria-expanded={formatToolbarOpen}
          aria-label={formatToolbarOpen ? "Hide formatting toolbar" : "Show formatting toolbar"}
          title={formatToolbarOpen
            ? "Hide Formatting Options (Ctrl+Shift+F)"
            : "Formatting Options (Ctrl+Shift+F)"}
          class="flex h-5 w-5 shrink-0 items-center justify-center rounded transition {formatToolbarOpen
            ? 'bg-amber-400 text-slate-900'
            : 'opacity-65 hover:bg-black/10 hover:opacity-100'}"
        >
          <ALargeSmall class="h-3.5 w-3.5" />
        </button>
      {/if}
    </div>
  {/if}

  <!-- Explicit Z-Order Layer Menu -->
  {#if showZMenu && !isRolledUp}
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div
      ondblclick={(e) => e.stopPropagation()}
      onpointerup={(e) => e.stopPropagation()}
      style="background-color: {palette.isDark ? '#0f172a' : '#ffffff'}; color: {palette.isDark ? '#f8fafc' : '#0f172a'}; border-color: {palette.border};"
      class="absolute left-2 top-8 z-40 w-56 space-y-1 rounded-xl border p-2 text-[11px] shadow-2xl"
    >
      <div class="px-1.5 py-0.5 text-[10px] font-bold uppercase tracking-wider opacity-60">
        Window Layer
      </div>
      <button
        type="button"
        onclick={() => {
          onSetZLayer("top");
          showZMenu = false;
        }}
        class="flex w-full items-center gap-2 rounded-lg px-2 py-1.5 text-left transition {zLayer === 'top'
          ? 'bg-amber-400 font-semibold text-slate-900'
          : 'hover:bg-current/10'}"
      >
        <ArrowUpToLine class="h-3.5 w-3.5 shrink-0" />
        <span>Always on Top</span>
      </button>
      <button
        type="button"
        onclick={() => {
          onSetZLayer("normal");
          showZMenu = false;
        }}
        class="flex w-full items-center gap-2 rounded-lg px-2 py-1.5 text-left transition {zLayer === 'normal'
          ? 'bg-amber-400 font-semibold text-slate-900'
          : 'hover:bg-current/10'}"
      >
        <Layers class="h-3.5 w-3.5 shrink-0" />
        <span>Normal Window</span>
      </button>
      <button
        type="button"
        onclick={() => {
          onSetZLayer("desktop");
          showZMenu = false;
        }}
        class="flex w-full items-center gap-2 rounded-lg px-2 py-1.5 text-left transition {zLayer === 'desktop'
          ? 'bg-amber-400 font-semibold text-slate-900'
          : 'hover:bg-current/10'}"
      >
        <MonitorDown class="h-3.5 w-3.5 shrink-0" />
        <span>Pin to Desktop (Behind Apps)</span>
      </button>
      <button
        type="button"
        onclick={() => {
          onResetPosition();
          showZMenu = false;
        }}
        class="mt-1 flex w-full items-center gap-2 rounded-lg border-t border-current/10 px-2 pt-2 pb-1 text-left transition hover:bg-current/10"
      >
        <RotateCcw class="h-3.5 w-3.5 shrink-0" />
        <span>Reset Position to Primary Screen</span>
      </button>
      <p class="px-1.5 pt-1 text-[10px] opacity-65">
        Re-opening a Desktop note from Tray or Dock restores it to Normal.
      </p>
    </div>
  {/if}

  <input
    bind:this={texInputEl}
    type="file"
    accept=".png,.svg,.webp,.jpg,image/png,image/svg+xml,image/webp"
    class="hidden"
    onchange={(e) => {
      const f = e.currentTarget.files?.[0];
      if (f) void onImportTextureFile(f);
      e.currentTarget.value = "";
    }}
  />

  <!-- 3-Tab Mini Style Studio Popover -->
  {#if showStyleMenu && !isRolledUp}
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div
      ondblclick={(e) => e.stopPropagation()}
      onpointerup={(e) => e.stopPropagation()}
      style="background-color: {palette.isDark ? '#0f172a' : '#ffffff'}; color: {palette.isDark ? '#f8fafc' : '#0f172a'}; border-color: {palette.border};"
      class="absolute right-2 top-8 z-40 w-68 rounded-xl border p-3 shadow-2xl"
    >
      <div class="mb-2.5 grid grid-cols-3 gap-1 rounded-lg bg-current/10 p-0.5 text-[10px] font-semibold">
        <button
          type="button"
          onclick={() => (styleTab = "color")}
          class="rounded-md py-1 transition {styleTab === 'color' ? 'bg-amber-400 text-slate-900' : 'opacity-75'}"
        >
          Color
        </button>
        <button
          type="button"
          onclick={() => (styleTab = "texture")}
          class="rounded-md py-1 transition {styleTab === 'texture' ? 'bg-amber-400 text-slate-900' : 'opacity-75'}"
        >
          Texture
        </button>
        <button
          type="button"
          onclick={() => (styleTab = "presets")}
          class="rounded-md py-1 transition {styleTab === 'presets' ? 'bg-amber-400 text-slate-900' : 'opacity-75'}"
        >
          Presets
        </button>
      </div>

      {#if styleTab === "color"}
        <div class="space-y-3">
          <ColorPicker
            value={colorHex}
            isDarkSurface={palette.isDark}
            onChange={onColorChange}
          />

          <div>
            <div class="mb-1 flex items-center justify-between text-[11px] font-semibold opacity-75">
              <span>Opacity</span>
              <span>{Math.round(opacity * 100)}%</span>
            </div>
            <input
              type="range"
              min="0.2"
              max="1"
              step="0.05"
              value={opacity}
              oninput={(e) => onOpacityChange(parseFloat(e.currentTarget.value))}
              class="w-full accent-amber-400"
            />
          </div>

          <button
            type="button"
            onclick={onToggleLightweight}
            class="flex w-full items-center justify-between rounded-lg border px-2.5 py-1.5 text-xs font-medium transition {isLightweight
              ? 'border-emerald-400 bg-emerald-500/15 text-emerald-500'
              : 'border-current/20 hover:bg-current/5'}"
          >
            <span class="flex items-center gap-1.5">
              <Feather class="h-3.5 w-3.5" />
              Super Lightweight
            </span>
            <span>{isLightweight ? "ON" : "OFF"}</span>
          </button>
        </div>
      {:else if styleTab === "texture"}
        <div class="space-y-2.5">
          <div class="grid max-h-36 grid-cols-2 gap-1.5 overflow-y-auto">
            {#each PROCEDURAL_TEXTURES as tex (tex.id)}
              {@const preview = getTextureStyle(tex.id, palette.isDark, customTextures)}
              <button
                type="button"
                onclick={() => updateTextureBase(tex.id)}
                style="background-color: {colorHex}; color: {palette.text}; {preview}"
                class="rounded-lg border px-2 py-2 text-left text-[10px] font-semibold transition {texSpec.baseId ===
                tex.id
                  ? 'ring-2 ring-amber-400'
                  : 'border-black/15 opacity-85 hover:opacity-100'}"
              >
                {tex.name}
              </button>
            {/each}
            {#each customTextures as tex (tex.id)}
              {@const preview = getTextureStyle(tex.id, palette.isDark, customTextures)}
              <button
                type="button"
                onclick={() => updateTextureBase(tex.id)}
                style="background-color: {colorHex}; color: {palette.text}; {preview}"
                class="truncate rounded-lg border px-2 py-2 text-left text-[10px] font-semibold transition {texSpec.baseId ===
                tex.id
                  ? 'ring-2 ring-amber-400'
                  : 'border-black/15 opacity-85 hover:opacity-100'}"
              >
                {tex.name}
              </button>
            {/each}
          </div>

          {#if texSpec.baseId !== "none"}
            <div class="space-y-2 rounded-lg border border-current/15 p-2">
              <div class="text-[10px] font-semibold uppercase tracking-wider opacity-70">
                Fit & Tiling
              </div>
              <div class="grid grid-cols-4 gap-1 text-[10px]">
                {#each [
                  { id: "tile", label: "Tile" },
                  { id: "contain", label: "Fit" },
                  { id: "cover", label: "Cover" },
                  { id: "stretch", label: "Stretch" },
                ] as opt (opt.id)}
                  <button
                    type="button"
                    onclick={() => updateTextureMode(opt.id as TextureFitMode)}
                    class="rounded py-1 font-medium transition {texSpec.mode === opt.id
                      ? 'bg-amber-400 text-slate-900 font-bold'
                      : 'border border-current/15 opacity-75 hover:opacity-100'}"
                  >
                    {opt.label}
                  </button>
                {/each}
              </div>

              {#if texSpec.mode === "tile"}
                <div>
                  <div class="mb-0.5 flex items-center justify-between text-[10px] opacity-75">
                    <span>Tile Scale</span>
                    <span class="font-mono font-semibold">{texSpec.scale}%</span>
                  </div>
                  <input
                    type="range"
                    min="25"
                    max="250"
                    step="5"
                    value={texSpec.scale}
                    oninput={(e) => updateTextureScale(Number(e.currentTarget.value))}
                    class="w-full accent-amber-400"
                  />
                </div>
              {/if}

              <div>
                <div class="mb-0.5 flex items-center justify-between text-[10px] opacity-75">
                  <span>Texture Opacity</span>
                  <span class="font-mono font-semibold">{texSpec.opacity}%</span>
                </div>
                <input
                  type="range"
                  min="5"
                  max="100"
                  step="5"
                  value={texSpec.opacity}
                  oninput={(e) => updateTextureOpacity(Number(e.currentTarget.value))}
                  class="w-full accent-amber-400"
                />
              </div>
            </div>
          {/if}

          <button
            type="button"
            onclick={() => texInputEl?.click()}
            class="flex w-full items-center justify-center gap-1.5 rounded-lg border border-current/20 py-1.5 text-[11px] font-medium hover:bg-current/10"
          >
            <Upload class="h-3 w-3" />
            <span>Import Image / Texture (PNG / SVG)</span>
          </button>
        </div>
      {:else}
        <div class="space-y-2.5">
          <div class="max-h-40 space-y-1 overflow-y-auto">
            {#each presets as preset (preset.id)}
              {@const pPal = palette}
              <button
                type="button"
                onclick={() => onApplyPreset(preset)}
                class="flex w-full items-center justify-between rounded-lg border border-current/15 px-2 py-1.5 text-left text-xs transition hover:bg-current/10"
              >
                <span class="flex min-w-0 items-center gap-2">
                  <span
                    class="h-3.5 w-3.5 shrink-0 rounded-full border border-black/20"
                    style="background-color: {preset.colorHex}"
                  ></span>
                  <span class="truncate font-medium">{preset.name}</span>
                </span>
                <span class="text-[10px] opacity-60" style="color: {pPal.isDark ? '#cbd5e1' : '#475569'}">
                  {parseTextureSpec(preset.textureId).baseId}
                </span>
              </button>
            {/each}
          </div>

          <form
            onsubmit={(e) => {
              e.preventDefault();
              void submitSavePreset();
            }}
            class="flex gap-1 border-t border-current/15 pt-2"
          >
            <input
              type="text"
              bind:value={newPresetName}
              placeholder="Save current as preset..."
              class="min-w-0 flex-1 rounded-lg border border-current/20 bg-transparent px-2 py-1 text-[11px] outline-none"
            />
            <button
              type="submit"
              disabled={!newPresetName.trim()}
              class="rounded-lg bg-amber-400 px-2.5 py-1 text-[11px] font-bold text-slate-900 disabled:opacity-45"
            >
              Save
            </button>
          </form>
        </div>
      {/if}
    </div>
  {/if}
</div>
