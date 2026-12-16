<script lang="ts">
  import type { NotoEmojiEntry } from "../emoji/notoData";

  interface Props {
    items: NotoEmojiEntry[];
    selectedIndex: number;
    isDark: boolean;
    onSelect: (entry: NotoEmojiEntry) => void;
  }

  let { items, selectedIndex, isDark, onSelect }: Props = $props();
</script>

{#if items.length > 0}
  <div
    class="w-60 overflow-hidden rounded-xl border shadow-xl {isDark
      ? 'border-slate-700 bg-slate-900 text-slate-100'
      : 'border-slate-200 bg-white text-slate-900'}"
  >
    <div class="max-h-48 overflow-y-auto p-1">
      {#each items as entry, idx (entry.shortcode)}
        <button
          type="button"
          onmousedown={(e) => {
            e.preventDefault();
            onSelect(entry);
          }}
          class="flex w-full items-center gap-2 rounded-lg px-2 py-1 text-left text-xs transition {idx ===
          selectedIndex
            ? 'bg-amber-400 text-slate-900'
            : 'hover:bg-current/10'}"
        >
          <span class="noto-emoji text-base leading-none">{entry.char}</span>
          <span class="truncate font-mono text-[11px] font-semibold">:{entry.shortcode}:</span>
          <span class="ml-auto truncate text-[10px] opacity-65">{entry.name}</span>
        </button>
      {/each}
    </div>
  </div>
{/if}
