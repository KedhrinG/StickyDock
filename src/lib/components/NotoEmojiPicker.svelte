<script lang="ts">
  import { ExternalLink, Search } from "lucide-svelte";
  import { api } from "../api/tauri";
  import {
    EMOJI_CATEGORIES,
    loadRecentEmojis,
    NOTO_EMOJIS,
    recordRecentEmoji,
    searchEmojis,
    type EmojiCategory,
    type NotoEmojiEntry,
  } from "../emoji/notoData";

  interface Props {
    isDark: boolean;
    onSelect: (emojiChar: string) => void;
    onClose: () => void;
  }

  let { isDark, onSelect, onClose }: Props = $props();

  let query = $state("");
  let activeCategory = $state<EmojiCategory>("Smileys");
  let recents = $state<string[]>(loadRecentEmojis());

  const filtered = $derived.by((): NotoEmojiEntry[] => {
    if (query.trim()) {
      return searchEmojis(query, 64);
    }
    return NOTO_EMOJIS.filter((e) => e.category === activeCategory);
  });

  function pick(char: string) {
    recordRecentEmoji(char);
    recents = loadRecentEmojis();
    onSelect(char);
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  onclick={(e) => e.stopPropagation()}
  onkeydown={(e) => {
    if (e.key === "Escape") onClose();
  }}
  class="w-72 rounded-xl border shadow-2xl {isDark
    ? 'border-slate-700 bg-slate-900 text-slate-100'
    : 'border-slate-200 bg-white text-slate-900'}"
>
  <!-- Search -->
  <div class="border-b border-current/10 p-2">
    <div class="relative">
      <Search class="pointer-events-none absolute left-2.5 top-1/2 h-3.5 w-3.5 -translate-y-1/2 opacity-50" />
      <input
        type="text"
        bind:value={query}
        placeholder="Search emoji or :shortcode..."
        class="w-full rounded-lg border border-current/15 bg-transparent py-1 pl-8 pr-2 text-xs outline-none focus:border-amber-400"
      />
    </div>
  </div>

  <!-- Category Tabs -->
  {#if !query.trim()}
    <div class="flex items-center gap-0.5 overflow-x-auto border-b border-current/10 px-1.5 py-1 text-[10px] font-semibold">
      {#each EMOJI_CATEGORIES as cat (cat)}
        <button
          type="button"
          onclick={() => (activeCategory = cat)}
          class="shrink-0 rounded px-1.5 py-0.5 transition {activeCategory === cat
            ? 'bg-amber-400 text-slate-900'
            : 'opacity-70 hover:bg-current/10 hover:opacity-100'}"
        >
          {cat}
        </button>
      {/each}
    </div>
  {/if}

  <!-- Recent Strip -->
  {#if !query.trim() && recents.length > 0}
    <div class="border-b border-current/10 px-2 py-1.5">
      <div class="mb-1 text-[10px] font-semibold uppercase tracking-wider opacity-55">
        Recent
      </div>
      <div class="flex flex-wrap gap-1">
        {#each recents.slice(0, 8) as char (char)}
          <button
            type="button"
            onclick={() => pick(char)}
            class="noto-emoji flex h-7 w-7 items-center justify-center rounded-md text-base transition hover:bg-current/10"
          >
            {char}
          </button>
        {/each}
      </div>
    </div>
  {/if}

  <!-- Emoji Grid -->
  <div class="grid max-h-44 grid-cols-8 gap-0.5 overflow-y-auto p-2">
    {#each filtered as entry (entry.shortcode)}
        <button
          type="button"
          title=":{entry.shortcode}: — {entry.name}"
          onclick={() => pick(entry.char)}
          class="noto-emoji flex h-8 w-8 items-center justify-center rounded-md text-xl leading-none transition hover:scale-110 hover:bg-current/10"
        >
          {entry.char}
        </button>
    {/each}
    {#if filtered.length === 0}
      <div class="col-span-8 py-6 text-center text-xs opacity-60">
        No matching emoji
      </div>
    {/if}
  </div>

  <!-- Google Noto Emoji Attribution Footer -->
  <div class="flex items-center justify-between border-t border-current/10 px-2.5 py-1.5 text-[10px] opacity-75">
    <a
      href="https://github.com/googlefonts/noto-emoji"
      onclick={(e) => {
        e.preventDefault();
        void api.openExternalUrl("https://github.com/googlefonts/noto-emoji");
      }}
      class="inline-flex items-center gap-1 font-medium hover:text-amber-500 hover:underline"
    >
      <span>Google Noto Emoji</span>
      <ExternalLink class="h-2.5 w-2.5" />
    </a>
    <a
      href="https://github.com/googlefonts/noto-emoji/blob/main/LICENSE"
      onclick={(e) => {
        e.preventDefault();
        void api.openExternalUrl("https://github.com/googlefonts/noto-emoji/blob/main/LICENSE");
      }}
      class="hover:text-amber-500 hover:underline"
    >
      Apache 2.0 / OFL 1.1
    </a>
  </div>
</div>
