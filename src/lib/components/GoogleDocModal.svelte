<script lang="ts">
  import { untrack } from "svelte";
  import {
    AlertCircle,
    Check,
    Copy,
    ExternalLink,
    FileText,
    Globe,
    RefreshCw,
    X,
  } from "lucide-svelte";
  import { api } from "../api/tauri";
  import type { MirrorMode, Note, ShareRole } from "../api/types";

  interface Props {
    note: Note;
    onClose: () => void;
    onNoteUpdated: (note: Note) => void;
  }

  let { note, onClose, onNoteUpdated }: Props = $props();

  let busy = $state(false);
  let externalEditPrompt = $state(false);
  let docUrl = $state<string | null>(untrack(() => note.linkedDocUrl));
  let selectedRole = $state<ShareRole>("private");
  let copied = $state(false);
  let errorMsg = $state<string | null>(null);
  let successMsg = $state<string | null>(null);

  function errText(err: unknown): string {
    if (typeof err === "object" && err !== null && "message" in err) {
      return String((err as { message: unknown }).message);
    }
    return String(err);
  }

  async function runMirror(mode: MirrorMode) {
    busy = true;
    errorMsg = null;
    successMsg = null;
    try {
      const res = await api.mirrorNoteToGoogleDoc(note.id, mode);
      docUrl = res.docUrl;
      if (res.status === "external_edit_detected") {
        externalEditPrompt = true;
      } else {
        externalEditPrompt = false;
        successMsg = "Mirrored cleanly to Google Docs.";
        const refreshed = await api.getNote(note.id);
        onNoteUpdated(refreshed);
      }
    } catch (err) {
      errorMsg = errText(err);
    } finally {
      busy = false;
    }
  }

  async function updateShare(role: ShareRole) {
    selectedRole = role;
    busy = true;
    errorMsg = null;
    successMsg = null;
    try {
      const res = await api.setDocSharePermission(note.id, role);
      docUrl = res.docUrl;
      successMsg =
        role === "private"
          ? "Doc sharing set to Private."
          : `Anyone with link can now ${role === "reader" ? "View" : role === "commenter" ? "Comment" : "Edit"}.`;
    } catch (err) {
      errorMsg = errText(err);
    } finally {
      busy = false;
    }
  }

  async function copyLink() {
    if (!docUrl) return;
    await navigator.clipboard.writeText(docUrl);
    copied = true;
    setTimeout(() => (copied = false), 2000);
  }
</script>

<div class="fixed inset-0 z-50 flex items-center justify-center bg-black/55 p-4 backdrop-blur-xs">
  <div
    class="w-full max-w-md overflow-hidden rounded-2xl border border-slate-200 bg-white shadow-2xl dark:border-slate-700 dark:bg-slate-900"
  >
    <div class="flex items-center justify-between border-b border-slate-200 px-5 py-3.5 dark:border-slate-800">
      <div class="flex items-center gap-2">
        <FileText class="h-4 w-4 text-blue-500" />
        <h2 class="text-sm font-bold text-slate-900 dark:text-slate-100">
          Mirror to Google Doc & Share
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

    <div class="space-y-4 p-5 text-xs">
      {#if errorMsg}
        <div class="flex items-start gap-2 rounded-lg border border-red-500/40 bg-red-500/10 p-2.5 text-red-600 dark:text-red-300">
          <AlertCircle class="mt-0.5 h-3.5 w-3.5 shrink-0" />
          <span>{errorMsg}</span>
        </div>
      {/if}

      {#if successMsg}
        <div class="flex items-center gap-2 rounded-lg border border-emerald-500/40 bg-emerald-500/10 p-2.5 text-emerald-700 dark:text-emerald-300">
          <Check class="h-3.5 w-3.5 shrink-0" />
          <span>{successMsg}</span>
        </div>
      {/if}

      {#if externalEditPrompt}
        <div class="space-y-2.5 rounded-xl border border-amber-400/60 bg-amber-50 p-3 dark:bg-amber-950/30">
          <div class="font-bold text-amber-900 dark:text-amber-200">
            This Google Doc was edited externally
          </div>
          <p class="text-[11px] text-amber-800 dark:text-amber-300">
            Changes were made directly in Google Docs since the last mirror. Choose whether to overwrite the existing Doc or publish as a new Google Doc.
          </p>
          <div class="flex gap-2">
            <button
              type="button"
              disabled={busy}
              onclick={() => void runMirror("overwrite_existing")}
              class="rounded-lg bg-amber-400 px-3 py-1.5 text-[11px] font-bold text-slate-900 hover:bg-amber-300"
            >
              Overwrite Existing Doc
            </button>
            <button
              type="button"
              disabled={busy}
              onclick={() => void runMirror("create_new")}
              class="rounded-lg bg-blue-600 px-3 py-1.5 text-[11px] font-bold text-white hover:bg-blue-500"
            >
              Publish as New Doc
            </button>
          </div>
        </div>
      {/if}

      <div class="space-y-2">
        <button
          type="button"
          disabled={busy}
          onclick={() => void runMirror("auto")}
          class="flex w-full items-center justify-center gap-2 rounded-xl bg-blue-600 py-2 text-xs font-bold text-white hover:bg-blue-500 disabled:opacity-50"
        >
          <RefreshCw class="h-3.5 w-3.5 {busy ? 'animate-spin' : ''}" />
          <span>{docUrl ? "Sync Note to Google Doc" : "Mirror to Google Doc"}</span>
        </button>

        {#if docUrl}
          <div class="flex items-center gap-1.5 rounded-xl border border-slate-200 bg-slate-50 p-2 dark:border-slate-700 dark:bg-slate-800">
            <input
              type="text"
              readonly
              value={docUrl}
              class="min-w-0 flex-1 bg-transparent font-mono text-[11px] text-slate-700 outline-none dark:text-slate-200"
            />
            <button
              type="button"
              onclick={() => void copyLink()}
              title="Copy Doc Link"
              class="rounded-lg p-1.5 text-slate-600 hover:bg-slate-200 dark:text-slate-300 dark:hover:bg-slate-700"
            >
              {#if copied}
                <Check class="h-3.5 w-3.5 text-emerald-500" />
              {:else}
                <Copy class="h-3.5 w-3.5" />
              {/if}
            </button>
            <a
              href={docUrl}
              onclick={(e) => {
                e.preventDefault();
                if (docUrl) void api.openExternalUrl(docUrl);
              }}
              title="Open in Browser"
              class="rounded-lg p-1.5 text-blue-600 hover:bg-blue-500/15 dark:text-blue-400"
            >
              <ExternalLink class="h-3.5 w-3.5" />
            </a>
          </div>

          <div class="space-y-1.5 pt-1">
            <div class="flex items-center gap-1.5 font-semibold text-slate-700 dark:text-slate-300">
              <Globe class="h-3.5 w-3.5 text-blue-500" />
              <span>Share Link Access</span>
            </div>
            <div class="grid grid-cols-4 gap-1.5">
              {#each [
                { role: "private", label: "Private" },
                { role: "reader", label: "Viewer" },
                { role: "commenter", label: "Commenter" },
                { role: "writer", label: "Editor" },
              ] as opt (opt.role)}
                <button
                  type="button"
                  disabled={busy}
                  onclick={() => void updateShare(opt.role as ShareRole)}
                  class="rounded-lg border py-1.5 text-[11px] font-semibold transition {selectedRole ===
                  opt.role
                    ? 'border-blue-500 bg-blue-500 text-white'
                    : 'border-slate-200 text-slate-600 hover:bg-slate-100 dark:border-slate-700 dark:text-slate-300 dark:hover:bg-slate-800'}"
                >
                  {opt.label}
                </button>
              {/each}
            </div>
          </div>
        {/if}
      </div>
    </div>
  </div>
</div>
