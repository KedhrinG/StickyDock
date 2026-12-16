<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import {
    ArrowUpRight,
    Eye,
    Lock,
    Pin,
    Plus,
    Search,
    StickyNote,
  } from "lucide-svelte";
  import { api } from "../lib/api/tauri";
  import type { NoteWithWindowState, VaultStatus } from "../lib/api/types";

  let notes = $state<NoteWithWindowState[]>([]);
  let vaultStatus = $state<VaultStatus | null>(null);
  let search = $state("");
  let loading = $state(true);
  const unlisteners: Array<() => void> = [];

  const filteredNotes = $derived.by(() => {
    const q = search.trim().toLowerCase();
    if (!q) return notes;
    return notes.filter(
      (n) =>
        n.title.toLowerCase().includes(q) ||
        n.plainText.toLowerCase().includes(q) ||
        (n.appFriendlyName ?? "").toLowerCase().includes(q) ||
        n.tags.some((t) => t.toLowerCase().includes(q)),
    );
  });

  async function reload() {
    loading = true;
    try {
      const vs = await api.getVaultStatus();
      vaultStatus = vs;
      if (!vs.isLocked) {
        notes = await api.listNotes();
      } else {
        notes = [];
      }
    } finally {
      loading = false;
    }
  }

  onMount(async () => {
    await reload();
    unlisteners.push(
      await api.onNotesChanged(() => {
        void reload();
      }),
      await api.onVaultLocked(() => {
        void reload();
      }),
      await api.onVaultUnlocked(() => {
        void reload();
      }),
    );
  });

  onDestroy(() => {
    for (const unlisten of unlisteners) {
      unlisten();
    }
  });

  async function handleNewNote() {
    await api.createNote({}, true);
  }

  async function handleOpenNote(id: string) {
    await api.openNoteWindow(id);
  }

  async function handleOpenDock() {
    await api.openDockWindow();
  }
</script>

<div class="flex h-full flex-col overflow-hidden rounded-2xl border border-slate-200 bg-white text-slate-900 shadow-2xl dark:border-slate-700 dark:bg-slate-900 dark:text-slate-100">
  <!-- Compact Quick View Header -->
  <header class="flex items-center justify-between gap-2 border-b border-slate-200 bg-slate-50 px-3 py-2.5 dark:border-slate-800 dark:bg-slate-950/60">
    <div class="flex items-center gap-2">
      <div class="flex h-6 w-6 items-center justify-center rounded-lg bg-amber-400 text-slate-900">
        <StickyNote class="h-3.5 w-3.5" />
      </div>
      <span class="text-xs font-bold tracking-tight">StickyDock Quick View</span>
    </div>

    <div class="flex items-center gap-1">
      <button
        type="button"
        disabled={Boolean(vaultStatus?.isLocked)}
        onclick={() => void handleNewNote()}
        title="New Sticky Note (Ctrl+Alt+N)"
        class="inline-flex items-center gap-1 rounded-lg bg-amber-400 px-2.5 py-1 text-[11px] font-bold text-slate-900 hover:bg-amber-300 disabled:opacity-45"
      >
        <Plus class="h-3 w-3" />
        <span>New</span>
      </button>

      <button
        type="button"
        onclick={() => void api.toggleAllNotes()}
        title="Show / Hide All Notes (Ctrl+Alt+H)"
        class="rounded-lg p-1.5 text-slate-600 hover:bg-slate-200/70 dark:text-slate-300 dark:hover:bg-slate-800"
      >
        <Eye class="h-3.5 w-3.5" />
      </button>

      <button
        type="button"
        onclick={() => void handleOpenDock()}
        title="Open Full Dock Window (Ctrl+Alt+D)"
        class="inline-flex items-center gap-1 rounded-lg border border-slate-200 px-2 py-1 text-[11px] font-semibold hover:bg-slate-100 dark:border-slate-700 dark:hover:bg-slate-800"
      >
        <span>Dock</span>
        <ArrowUpRight class="h-3 w-3" />
      </button>
    </div>
  </header>

  {#if vaultStatus?.isLocked}
    <div class="flex flex-1 flex-col items-center justify-center p-6 text-center">
      <div class="mb-3 flex h-11 w-11 items-center justify-center rounded-2xl bg-amber-400/20 text-amber-500">
        <Lock class="h-5 w-5" />
      </div>
      <h3 class="text-sm font-bold">Vault Locked</h3>
      <p class="mt-1 text-xs text-slate-500 dark:text-slate-400">
        Unlock StickyDock with your Master Password or Windows Hello.
      </p>
      <button
        type="button"
        onclick={() => void handleOpenDock()}
        class="mt-4 rounded-xl bg-amber-400 px-4 py-2 text-xs font-bold text-slate-900 hover:bg-amber-300"
      >
        Open Unlock Screen
      </button>
    </div>
  {:else}
    <!-- Search -->
    <div class="border-b border-slate-200 px-3 py-2 dark:border-slate-800">
      <div class="relative">
        <Search class="pointer-events-none absolute left-2.5 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-slate-400" />
        <input
          type="text"
          bind:value={search}
          placeholder="Quick search notes..."
          class="w-full rounded-lg border border-slate-200 bg-slate-50 py-1.5 pl-8 pr-3 text-xs outline-none focus:border-amber-400 dark:border-slate-700 dark:bg-slate-800"
        />
      </div>
    </div>

    <!-- Scrollable Note List -->
    <div class="flex-1 space-y-1.5 overflow-y-auto p-2.5">
      {#if filteredNotes.length === 0 && !loading}
        <div class="py-10 text-center text-xs text-slate-500 dark:text-slate-400">
          {search.trim() ? "No matching notes." : "No notes yet — click New above."}
        </div>
      {:else}
        {#each filteredNotes as n (n.id)}
          <button
            type="button"
            onclick={() => void handleOpenNote(n.id)}
            class="group flex w-full items-stretch gap-2.5 rounded-xl border border-slate-200 bg-white p-2 text-left transition hover:border-amber-400 hover:bg-slate-50 dark:border-slate-800 dark:bg-slate-900/80 dark:hover:bg-slate-800/70"
          >
            <div
              class="w-1.5 shrink-0 rounded-full"
              style="background-color: {n.colorHex};"
            ></div>
            <div class="min-w-0 flex-1">
              <div class="flex items-center justify-between gap-2">
                <div class="flex min-w-0 items-center gap-1">
                  {#if n.isPinned}
                    <Pin class="h-3 w-3 shrink-0 fill-current text-amber-500" />
                  {/if}
                  <span class="truncate text-xs font-bold">
                    {n.title.trim() || "Untitled Note"}
                  </span>
                </div>
                <div class="flex shrink-0 items-center gap-1">
                  {#if n.windowState?.zLayer === "desktop"}
                    <span class="rounded bg-indigo-500/15 px-1.5 py-0.5 text-[9px] font-semibold text-indigo-500">
                      Desktop
                    </span>
                  {:else if n.windowState?.isOpen}
                    <span class="rounded bg-emerald-500/15 px-1.5 py-0.5 text-[9px] font-semibold text-emerald-500">
                      Open
                    </span>
                  {/if}
                </div>
              </div>
              <p class="mt-0.5 line-clamp-2 text-[11px] leading-snug text-slate-500 dark:text-slate-400">
                {n.plainText.trim() || "Empty note — click to open"}
              </p>
              {#if n.appFriendlyName || n.tags.length > 0}
                <div class="mt-1 flex flex-wrap gap-1">
                  {#if n.appFriendlyName}
                    <span class="rounded bg-slate-100 px-1.5 py-0.5 text-[9px] font-medium text-slate-600 dark:bg-slate-800 dark:text-slate-300">
                      {n.appFriendlyName}
                    </span>
                  {/if}
                  {#each n.tags.slice(0, 3) as t (t)}
                    <span class="rounded bg-slate-100 px-1.5 py-0.5 text-[9px] text-slate-500 dark:bg-slate-800 dark:text-slate-400">
                      #{t}
                    </span>
                  {/each}
                </div>
              {/if}
            </div>
          </button>
        {/each}
      {/if}
    </div>
  {/if}
</div>
