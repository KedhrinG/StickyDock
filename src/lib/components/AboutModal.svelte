<script lang="ts">
  import { onMount } from "svelte";
  import { Bug, ExternalLink, Globe, MessageSquarePlus, StickyNote, X } from "lucide-svelte";
  import { api } from "../api/tauri";

  interface Props {
    onClose: () => void;
  }

  let { onClose }: Props = $props();
  let appVersion = $state("1.0.0");

  onMount(() => {
    void api.getAppVersion().then((v) => {
      appVersion = v;
    });
  });

  function openLink(url: string) {
    void api.openExternalUrl(url);
  }
</script>

<div class="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4 backdrop-blur-xs">
  <div
    class="w-full max-w-md overflow-hidden rounded-2xl border border-slate-200 bg-white shadow-2xl dark:border-slate-700 dark:bg-slate-900"
  >
    <div
      class="flex items-center justify-between border-b border-slate-200 px-5 py-3.5 dark:border-slate-800"
    >
      <div class="flex items-center gap-2">
        <StickyNote class="h-4 w-4 text-amber-500" />
        <h2 class="text-base font-bold text-slate-900 dark:text-slate-100">
          About StickyDock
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

    <div class="space-y-4 p-5 text-xs leading-relaxed text-slate-600 dark:text-slate-300">
      <div class="space-y-2">
        <p>
          <strong class="text-slate-900 dark:text-white">StickyDock v{appVersion}</strong> — Ultra-lightweight
          Windows desktop sticky notes powered by Tauri v2, Rust, Svelte 5, Tailwind CSS, and SQLite (SQLCipher).
        </p>
        <div class="flex flex-wrap items-center justify-between gap-2 pt-0.5">
          <span class="font-medium text-slate-800 dark:text-slate-100">
            By <strong>Kedhrin</strong> with <strong>AntiGravity</strong>
          </span>
          <a
            href="https://x.com/Kedhrin"
            onclick={(e) => {
              e.preventDefault();
              openLink("https://x.com/Kedhrin");
            }}
            class="inline-flex items-center gap-1 rounded-full border border-slate-200 bg-slate-100 px-2.5 py-0.5 font-semibold text-slate-800 transition hover:bg-slate-200 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-100 dark:hover:bg-slate-700"
          >
            <span class="font-bold">𝕏</span>
            <span>@Kedhrin</span>
            <ExternalLink class="h-2.5 w-2.5 opacity-65" />
          </a>
        </div>
        <div class="flex flex-wrap gap-3 pt-1">
          <a
            href="https://stickydock.kedhrin.com"
            onclick={(e) => {
              e.preventDefault();
              openLink("https://stickydock.kedhrin.com");
            }}
            class="inline-flex items-center gap-1 font-medium text-blue-600 hover:underline dark:text-blue-400"
          >
            <Globe class="h-3 w-3" />
            <span>stickydock.kedhrin.com</span>
          </a>
          <a
            href="https://github.com/KedhrinG/StickyDock"
            onclick={(e) => {
              e.preventDefault();
              openLink("https://github.com/KedhrinG/StickyDock");
            }}
            class="inline-flex items-center gap-1 font-medium text-blue-600 hover:underline dark:text-blue-400"
          >
            <span>GitHub Repo</span>
            <ExternalLink class="h-3 w-3" />
          </a>
          <a
            href="https://stickydock.kedhrin.com/privacy"
            onclick={(e) => {
              e.preventDefault();
              openLink("https://stickydock.kedhrin.com/privacy");
            }}
            class="inline-flex items-center gap-1 font-medium text-blue-600 hover:underline dark:text-blue-400"
          >
            <span>Privacy Policy</span>
            <ExternalLink class="h-3 w-3" />
          </a>
        </div>
      </div>

      <!-- Feedback & Bug Reports -->
      <div class="rounded-xl border border-slate-200 bg-slate-50 p-3 dark:border-slate-800 dark:bg-slate-800/50">
        <div class="mb-1.5 font-semibold text-slate-900 dark:text-slate-100">
          Feedback &amp; Bug Reports
        </div>
        <p class="mb-2.5 text-[11px] text-slate-500 dark:text-slate-400">
          Found a bug or have a feature idea? Submissions open directly on StickyDock's GitHub Issue Tracker.
        </p>
        <div class="flex flex-wrap gap-2">
          <button
            type="button"
            onclick={() =>
              openLink("https://github.com/KedhrinG/StickyDock/issues/new?template=bug_report.yml")}
            class="inline-flex items-center gap-1.5 rounded-lg bg-red-600 px-3 py-1.5 text-[11px] font-semibold text-white transition hover:bg-red-500"
          >
            <Bug class="h-3.5 w-3.5" />
            <span>Report a Bug</span>
          </button>
          <button
            type="button"
            onclick={() =>
              openLink("https://github.com/KedhrinG/StickyDock/issues/new?template=feature_request.yml")}
            class="inline-flex items-center gap-1.5 rounded-lg bg-amber-400 px-3 py-1.5 text-[11px] font-semibold text-slate-900 transition hover:bg-amber-300"
          >
            <MessageSquarePlus class="h-3.5 w-3.5" />
            <span>Submit Feedback</span>
          </button>
        </div>
      </div>

      <div class="rounded-xl border border-slate-200 bg-slate-50 p-3 dark:border-slate-800 dark:bg-slate-800/50">
        <div class="mb-1 font-semibold text-slate-900 dark:text-slate-100">
          Open-Source Emoji Attribution
        </div>
        <p class="mb-2">
          Emoji graphics &amp; shortcodes powered by <strong>Google Noto Emoji</strong>, licensed under
          Apache License 2.0 / SIL OFL 1.1.
        </p>
        <div class="flex flex-wrap gap-3">
          <a
            href="https://github.com/googlefonts/noto-emoji"
            onclick={(e) => {
              e.preventDefault();
              openLink("https://github.com/googlefonts/noto-emoji");
            }}
            class="inline-flex items-center gap-1 font-medium text-amber-600 hover:underline dark:text-amber-400"
          >
            <span>Noto Emoji GitHub</span>
            <ExternalLink class="h-3 w-3" />
          </a>
          <a
            href="https://www.apache.org/licenses/LICENSE-2.0"
            onclick={(e) => {
              e.preventDefault();
              openLink("https://www.apache.org/licenses/LICENSE-2.0");
            }}
            class="inline-flex items-center gap-1 font-medium text-amber-600 hover:underline dark:text-amber-400"
          >
            <span>Apache 2.0 License</span>
            <ExternalLink class="h-3 w-3" />
          </a>
          <a
            href="https://scripts.sil.org/OFL"
            onclick={(e) => {
              e.preventDefault();
              openLink("https://scripts.sil.org/OFL");
            }}
            class="inline-flex items-center gap-1 font-medium text-amber-600 hover:underline dark:text-amber-400"
          >
            <span>SIL OFL 1.1</span>
            <ExternalLink class="h-3 w-3" />
          </a>
        </div>
      </div>

      <p class="text-[11px] text-slate-500 dark:text-slate-400">
        100% Open Source dependencies: Tauri (MIT/Apache-2.0), Svelte (MIT), rusqlite (MIT), SQLCipher (BSD-3-Clause).
      </p>
    </div>
  </div>
</div>
