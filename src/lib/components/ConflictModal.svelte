<script lang="ts">
  import { AlertTriangle, Check, CopyPlus, Server, User, X } from "lucide-svelte";
  import { api } from "../api/tauri";
  import type { ConflictResolution, Note, RemoteNotePayload } from "../api/types";

  interface Props {
    note: Note;
    onResolved: (updated: Note) => void;
    onClose: () => void;
  }

  let { note, onResolved, onClose }: Props = $props();
  let busy = $state(false);
  let errorMsg = $state<string | null>(null);

  const remote = $derived.by((): RemoteNotePayload | null => {
    if (!note.remotePendingJson) return null;
    try {
      return JSON.parse(note.remotePendingJson) as RemoteNotePayload;
    } catch {
      return null;
    }
  });

  const localLines = $derived((note.plainText || "").split("\n"));
  const remoteLines = $derived((remote?.plainText || "").split("\n"));
  const maxLines = $derived(Math.max(localLines.length, remoteLines.length));

  async function resolve(strategy: ConflictResolution) {
    busy = true;
    errorMsg = null;
    try {
      const updated = await api.resolveNoteConflict(note.id, strategy);
      onResolved(updated);
    } catch (err) {
      errorMsg = String(err);
    } finally {
      busy = false;
    }
  }
</script>

<div class="fixed inset-0 z-50 flex items-center justify-center bg-black/55 p-4 backdrop-blur-xs">
  <div
    class="flex max-h-[88vh] w-full max-w-3xl flex-col overflow-hidden rounded-2xl border border-slate-200 bg-white shadow-2xl dark:border-slate-700 dark:bg-slate-900"
  >
    <div class="flex items-center justify-between border-b border-slate-200 px-5 py-3.5 dark:border-slate-800">
      <div class="flex items-center gap-2">
        <AlertTriangle class="h-4 w-4 text-amber-500" />
        <h2 class="text-sm font-bold text-slate-900 dark:text-slate-100">
          {note.hasConflict ? "Sync Conflict — Compare Versions" : "Newer Version on Google Drive"}
        </h2>
      </div>
      <button
        type="button"
        onclick={onClose}
        class="rounded-lg p-1 text-slate-500 hover:bg-slate-100 dark:hover:bg-slate-800"
      >
        <X class="h-4 w-4" />
      </button>
    </div>

    {#if errorMsg}
      <div class="mx-5 mt-3 rounded-lg border border-red-500/40 bg-red-500/10 px-3 py-2 text-xs text-red-500">
        {errorMsg}
      </div>
    {/if}

    <div class="grid flex-1 grid-cols-1 gap-4 overflow-y-auto p-5 md:grid-cols-2">
      <!-- Local Version -->
      <div class="flex flex-col rounded-xl border border-amber-400/50 bg-amber-50/40 p-3 dark:bg-amber-950/20">
        <div class="mb-2 flex items-center justify-between text-xs font-bold text-slate-900 dark:text-slate-100">
          <span class="flex items-center gap-1.5">
            <User class="h-3.5 w-3.5 text-amber-500" />
            <span>Your Local Version</span>
          </span>
          <span
            class="h-3.5 w-3.5 rounded-full border border-black/20"
            style="background-color: {note.colorHex}"
          ></span>
        </div>
        <div class="mb-2 text-xs font-semibold text-slate-800 dark:text-slate-200">
          {note.title || "Untitled Note"}
        </div>
        <div class="flex-1 space-y-0.5 rounded-lg border border-slate-200 bg-white p-2 font-mono text-[11px] dark:border-slate-800 dark:bg-slate-950">
          {#each Array.from({ length: maxLines }, (_, i) => i) as idx (idx)}
            {@const l = localLines[idx] ?? ""}
            {@const r = remoteLines[idx] ?? ""}
            <div class="whitespace-pre-wrap rounded px-1 {l !== r ? 'bg-amber-300/30 text-amber-950 dark:text-amber-200' : 'text-slate-700 dark:text-slate-300'}">
              {l || " "}
            </div>
          {/each}
        </div>
      </div>

      <!-- Server Version -->
      <div class="flex flex-col rounded-xl border border-sky-400/50 bg-sky-50/40 p-3 dark:bg-sky-950/20">
        <div class="mb-2 flex items-center justify-between text-xs font-bold text-slate-900 dark:text-slate-100">
          <span class="flex items-center gap-1.5">
            <Server class="h-3.5 w-3.5 text-sky-500" />
            <span>Google Drive Version</span>
          </span>
          {#if remote}
            <span
              class="h-3.5 w-3.5 rounded-full border border-black/20"
              style="background-color: {remote.colorHex}"
            ></span>
          {/if}
        </div>
        <div class="mb-2 text-xs font-semibold text-slate-800 dark:text-slate-200">
          {remote?.title || "Untitled Note"}
        </div>
        <div class="flex-1 space-y-0.5 rounded-lg border border-slate-200 bg-white p-2 font-mono text-[11px] dark:border-slate-800 dark:bg-slate-950">
          {#each Array.from({ length: maxLines }, (_, i) => i) as idx (idx)}
            {@const l = localLines[idx] ?? ""}
            {@const r = remoteLines[idx] ?? ""}
            <div class="whitespace-pre-wrap rounded px-1 {l !== r ? 'bg-sky-400/25 text-sky-950 dark:text-sky-200' : 'text-slate-700 dark:text-slate-300'}">
              {r || " "}
            </div>
          {/each}
        </div>
      </div>
    </div>

    <div class="flex flex-wrap items-center justify-end gap-2 border-t border-slate-200 px-5 py-3 dark:border-slate-800">
      <button
        type="button"
        disabled={busy}
        onclick={() => void resolve("keep_mine")}
        class="flex items-center gap-1.5 rounded-xl bg-amber-400 px-3.5 py-1.5 text-xs font-bold text-slate-900 hover:bg-amber-300 disabled:opacity-50"
      >
        <Check class="h-3.5 w-3.5" />
        <span>Keep Mine</span>
      </button>
      <button
        type="button"
        disabled={busy}
        onclick={() => void resolve("keep_server")}
        class="flex items-center gap-1.5 rounded-xl bg-sky-500 px-3.5 py-1.5 text-xs font-bold text-white hover:bg-sky-400 disabled:opacity-50"
      >
        <Server class="h-3.5 w-3.5" />
        <span>Keep Server</span>
      </button>
      <button
        type="button"
        disabled={busy}
        onclick={() => void resolve("keep_both")}
        class="flex items-center gap-1.5 rounded-xl border border-slate-300 px-3.5 py-1.5 text-xs font-semibold text-slate-700 hover:bg-slate-100 disabled:opacity-50 dark:border-slate-700 dark:text-slate-200 dark:hover:bg-slate-800"
      >
        <CopyPlus class="h-3.5 w-3.5" />
        <span>Keep Both as Conflict Copy</span>
      </button>
    </div>
  </div>
</div>
