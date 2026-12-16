<script lang="ts">
  import {
    Cloud,
    Feather,
    Info,
    LayoutGrid,
    List,
    Lock,
    Plus,
    RefreshCw,
    Search,
    Settings,
    StickyNote,
    X,
  } from "lucide-svelte";

  interface Props {
    searchQuery: string;
    viewMode: "masonry" | "list";
    lightweightMode: boolean;
    googleSignedIn: boolean;
    syncConfigured?: boolean;
    syncing: boolean;
    pendingSyncCount: number;
    onSearchInput: (value: string) => void;
    onViewModeChange: (mode: "masonry" | "list") => void;
    onToggleLightweight: () => void;
    onSyncNow: () => void;
    onNewNote: () => void;
    onOpenSettings: () => void;
    onOpenAbout: () => void;
    onLockVault: () => void;
  }

  let {
    searchQuery,
    viewMode,
    lightweightMode,
    googleSignedIn,
    syncConfigured = false,
    syncing,
    pendingSyncCount,
    onSearchInput,
    onViewModeChange,
    onToggleLightweight,
    onSyncNow,
    onNewNote,
    onOpenSettings,
    onOpenAbout,
    onLockVault,
  }: Props = $props();
</script>

<header
  class="flex flex-wrap items-center justify-between gap-3 border-b border-slate-200/80 bg-white/90 px-5 py-3.5 backdrop-blur dark:border-slate-800 dark:bg-slate-900/95"
>
  <div class="flex items-center gap-2.5">
    <div
      class="flex h-9 w-9 items-center justify-center rounded-xl bg-amber-300 text-slate-900 shadow-sm ring-1 ring-amber-400/60"
    >
      <StickyNote class="h-5 w-5" />
    </div>
    <div>
      <h1 class="text-base font-bold tracking-tight text-slate-900 dark:text-slate-100">
        StickyDock
      </h1>
    </div>
  </div>

  <!-- FTS5 Instant Search -->
  <div class="relative min-w-[220px] flex-1 max-w-md">
    <Search
      class="pointer-events-none absolute left-3 top-1/2 h-4 w-4 -translate-y-1/2 text-slate-400"
    />
    <input
      type="text"
      value={searchQuery}
      oninput={(e) => onSearchInput(e.currentTarget.value)}
      placeholder="Search notes, tags, programs (FTS5)..."
      class="w-full rounded-xl border border-slate-200 bg-slate-50 py-1.5 pl-9 pr-8 text-sm text-slate-900 outline-none transition focus:border-amber-400 focus:bg-white focus:ring-2 focus:ring-amber-300/40 dark:border-slate-700 dark:bg-slate-800/80 dark:text-slate-100 dark:focus:bg-slate-800"
    />
    {#if searchQuery}
      <button
        type="button"
        onclick={() => onSearchInput("")}
        title="Clear search"
        class="absolute right-2.5 top-1/2 -translate-y-1/2 rounded p-0.5 text-slate-400 hover:bg-slate-200/70 hover:text-slate-700 dark:hover:bg-slate-700 dark:hover:text-slate-200"
      >
        <X class="h-3.5 w-3.5" />
      </button>
    {/if}
  </div>

  <!-- Action Toolbar -->
  <div class="flex items-center gap-1.5">
    <div
      class="flex items-center rounded-lg border border-slate-200 bg-slate-100 p-0.5 dark:border-slate-700 dark:bg-slate-800"
    >
      <button
        type="button"
        onclick={() => onViewModeChange("masonry")}
        title="Masonry Grid View"
        class="rounded-md p-1.5 transition {viewMode === 'masonry'
          ? 'bg-white text-slate-900 shadow-xs dark:bg-slate-700 dark:text-white'
          : 'text-slate-500 hover:text-slate-800 dark:text-slate-400 dark:hover:text-slate-200'}"
      >
        <LayoutGrid class="h-4 w-4" />
      </button>
      <button
        type="button"
        onclick={() => onViewModeChange("list")}
        title="Compact List View"
        class="rounded-md p-1.5 transition {viewMode === 'list'
          ? 'bg-white text-slate-900 shadow-xs dark:bg-slate-700 dark:text-white'
          : 'text-slate-500 hover:text-slate-800 dark:text-slate-400 dark:hover:text-slate-200'}"
      >
        <List class="h-4 w-4" />
      </button>
    </div>

    <button
      type="button"
      onclick={onToggleLightweight}
      title="Toggle Global Super Lightweight Mode (Ctrl+Alt+L)"
      class="flex items-center gap-1.5 rounded-lg border px-2.5 py-1.5 text-xs font-medium transition {lightweightMode
        ? 'border-emerald-400/70 bg-emerald-50 text-emerald-700 dark:border-emerald-500/40 dark:bg-emerald-950/50 dark:text-emerald-300'
        : 'border-slate-200 bg-white text-slate-600 hover:bg-slate-50 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-300 dark:hover:bg-slate-700'}"
    >
      <Feather class="h-3.5 w-3.5" />
      <span class="hidden sm:inline">Lite</span>
    </button>

    <button
      type="button"
      onclick={onSyncNow}
      disabled={syncing}
      title={syncConfigured || googleSignedIn
        ? `Sync Now (${pendingSyncCount} pending)`
        : "Set up Folder Sync or Google Sync in Settings"}
      class="flex items-center gap-1 rounded-lg border px-2.5 py-1.5 text-xs font-medium transition {syncConfigured ||
      googleSignedIn
        ? 'border-blue-400/50 bg-blue-50 text-blue-700 hover:bg-blue-100 dark:border-blue-500/40 dark:bg-blue-950/40 dark:text-blue-300'
        : 'border-slate-200 bg-white text-slate-500 hover:bg-slate-50 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-400'}"
    >
      {#if syncing}
        <RefreshCw class="h-3.5 w-3.5 animate-spin" />
      {:else}
        <Cloud class="h-3.5 w-3.5" />
      {/if}
      <span class="hidden md:inline">{syncing ? "Syncing" : "Sync"}</span>
      {#if pendingSyncCount > 0 && googleSignedIn}
        <span class="rounded-full bg-blue-500 px-1.5 py-0.2 text-[10px] font-bold text-white">
          {pendingSyncCount}
        </span>
      {/if}
    </button>

    <button
      type="button"
      onclick={onLockVault}
      title="Lock Vault (Ctrl+Alt+Shift+L)"
      class="rounded-lg border border-slate-200 bg-white p-1.5 text-slate-600 transition hover:bg-slate-50 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-300 dark:hover:bg-slate-700"
    >
      <Lock class="h-4 w-4" />
    </button>

    <button
      type="button"
      onclick={onOpenSettings}
      title="Settings"
      class="rounded-lg border border-slate-200 bg-white p-1.5 text-slate-600 transition hover:bg-slate-50 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-300 dark:hover:bg-slate-700"
    >
      <Settings class="h-4 w-4" />
    </button>

    <button
      type="button"
      onclick={onOpenAbout}
      title="About & Open-Source Licenses"
      class="rounded-lg border border-slate-200 bg-white p-1.5 text-slate-600 transition hover:bg-slate-50 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-300 dark:hover:bg-slate-700"
    >
      <Info class="h-4 w-4" />
    </button>

    <button
      type="button"
      onclick={onNewNote}
      class="ml-1 flex items-center gap-1.5 rounded-xl bg-amber-400 px-3.5 py-1.5 text-sm font-semibold text-slate-900 shadow-xs transition hover:bg-amber-300 active:scale-[0.98]"
    >
      <Plus class="h-4 w-4" />
      <span>New Note</span>
    </button>
  </div>
</header>
