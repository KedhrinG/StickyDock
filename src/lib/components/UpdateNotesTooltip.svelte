<script lang="ts">
  import { FileText, X } from "lucide-svelte";
  import { parseReleaseNotes } from "../utils/releaseNotes";

  interface Props {
    version: string | null;
    notes: string | null;
    align?: "left" | "right";
    placement?: "bottom" | "top";
  }

  let {
    version,
    notes,
    align = "right",
    placement = "bottom",
  }: Props = $props();

  let open = $state(false);
  let containerEl = $state<HTMLDivElement | null>(null);
  let items = $derived(parseReleaseNotes(notes));

  $effect(() => {
    if (!open) return;

    function handlePointerDown(event: PointerEvent) {
      if (containerEl && !containerEl.contains(event.target as Node)) {
        open = false;
      }
    }

    function handleKeyDown(event: KeyboardEvent) {
      if (event.key === "Escape") {
        open = false;
      }
    }

    window.addEventListener("pointerdown", handlePointerDown);
    window.addEventListener("keydown", handleKeyDown);
    return () => {
      window.removeEventListener("pointerdown", handlePointerDown);
      window.removeEventListener("keydown", handleKeyDown);
    };
  });
</script>

{#if items.length > 0}
  <div class="relative inline-flex" bind:this={containerEl}>
    <button
      type="button"
      aria-expanded={open}
      aria-haspopup="dialog"
      onclick={() => (open = !open)}
      class="inline-flex items-center gap-1 rounded-lg border border-emerald-300/80 bg-white/75 px-2 py-1 text-[11px] font-medium text-emerald-800 transition hover:bg-white dark:border-emerald-800/70 dark:bg-emerald-950/60 dark:text-emerald-200 dark:hover:bg-emerald-900/60"
    >
      <FileText class="h-3 w-3 shrink-0" />
      <span>View changes</span>
    </button>

    {#if open}
      <div
        role="dialog"
        aria-label="Release changes"
        class="absolute z-50 w-72 max-w-[calc(100vw-2rem)] rounded-xl border border-slate-200 bg-white p-3 text-left text-slate-700 shadow-xl ring-1 ring-black/5 dark:border-slate-700 dark:bg-slate-900 dark:text-slate-200 dark:ring-white/10 {placement === 'top'
          ? 'bottom-full mb-2'
          : 'top-full mt-2'} {align === 'left' ? 'left-0' : 'right-0'}"
      >
        <div
          aria-hidden="true"
          class="pointer-events-none absolute h-2.5 w-2.5 rotate-45 border-slate-200 bg-white dark:border-slate-700 dark:bg-slate-900 {placement === 'top'
            ? '-bottom-[6px] border-b border-r'
            : '-top-[6px] border-l border-t'} {align === 'left' ? 'left-4' : 'right-4'}"
        ></div>

        <div class="mb-2 flex items-center justify-between gap-2">
          <span class="text-[11px] font-semibold text-slate-900 dark:text-slate-100">
            What's new{version ? ` in v${version}` : ""}
          </span>
          <button
            type="button"
            aria-label="Close release changes"
            onclick={() => (open = false)}
            class="rounded p-0.5 text-slate-400 transition hover:bg-slate-100 hover:text-slate-600 dark:hover:bg-slate-800 dark:hover:text-slate-200"
          >
            <X class="h-3 w-3" />
          </button>
        </div>

        <div class="max-h-48 overflow-y-auto pr-0.5">
          {#if items.length === 1}
            <p class="text-[11px] leading-relaxed text-slate-600 dark:text-slate-300">
              {items[0]}
            </p>
          {:else}
            <ul class="space-y-1 text-[11px] leading-snug text-slate-600 dark:text-slate-300">
              {#each items as item, idx (idx)}
                <li class="flex items-start gap-2">
                  <span class="mt-1.5 h-1.5 w-1.5 shrink-0 rounded-full bg-emerald-500"></span>
                  <span>{item}</span>
                </li>
              {/each}
            </ul>
          {/if}
        </div>
      </div>
    {/if}
  </div>
{/if}
