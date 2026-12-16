<script lang="ts">
  import { FileText, Palette, Pin, Plus, RotateCcw, Sparkles } from "lucide-svelte";
  import type {
    DistinctFilters,
    NoteSearchFilter,
    ThemePreset,
  } from "../api/types";

  export type DockGroupBy = "none" | "program" | "date";

  interface Props {
    presets: ThemePreset[];
    distinct: DistinctFilters;
    filter: NoteSearchFilter;
    groupBy: DockGroupBy;
    onQuickCreatePreset: (preset: ThemePreset) => void;
    onOpenThemes: () => void;
    onUpdateFilter: (patch: Partial<NoteSearchFilter>) => void;
    onGroupByChange: (groupBy: DockGroupBy) => void;
    onResetFilters: () => void;
  }

  let {
    presets,
    distinct,
    filter,
    groupBy,
    onQuickCreatePreset,
    onOpenThemes,
    onUpdateFilter,
    onGroupByChange,
    onResetFilters,
  }: Props = $props();

  const hasActiveFilters = $derived(
    Boolean(
      filter.pinnedOnly ||
        filter.mirroredOnly ||
        filter.colorHex ||
        filter.appExe ||
        filter.tag ||
        filter.query,
    ),
  );
</script>

<section
  class="flex flex-col gap-2.5 border-b border-slate-200/70 bg-slate-50/80 px-5 py-3 dark:border-slate-800/80 dark:bg-slate-900/60"
>
  <!-- Quick-Create Theme Preset Bar -->
  <div class="flex flex-wrap items-center gap-2">
    <span
      class="flex items-center gap-1 text-[11px] font-semibold uppercase tracking-wider text-slate-500 dark:text-slate-400"
    >
      <Sparkles class="h-3.5 w-3.5 text-amber-500" />
      Quick Create:
    </span>
    {#each presets as preset (preset.id)}
      <button
        type="button"
        onclick={() => onQuickCreatePreset(preset)}
        class="group flex items-center gap-1.5 rounded-full border border-slate-200/90 bg-white px-2.5 py-1 text-xs font-medium text-slate-700 shadow-2xs transition hover:-translate-y-0.5 hover:border-slate-300 hover:shadow-xs dark:border-slate-700 dark:bg-slate-800 dark:text-slate-200 dark:hover:border-slate-600"
      >
        <span
          class="h-3 w-3 rounded-full ring-1 ring-black/15"
          style="background-color: {preset.colorHex}"
        ></span>
        <span>{preset.name}</span>
        <Plus class="h-3 w-3 opacity-0 transition group-hover:opacity-70" />
      </button>
    {/each}

    <button
      type="button"
      onclick={onOpenThemes}
      class="ml-auto flex items-center gap-1 rounded-full border border-amber-400/50 bg-amber-400/15 px-2.5 py-1 text-xs font-semibold text-amber-700 transition hover:bg-amber-400/25 dark:text-amber-300"
    >
      <Palette class="h-3.5 w-3.5" />
      <span>Themes & Packs</span>
    </button>
  </div>

  <!-- Filter & Grouping Pills -->
  <div class="flex flex-wrap items-center gap-2 text-xs">
    <button
      type="button"
      onclick={onResetFilters}
      class="rounded-lg px-2.5 py-1 font-medium transition {!hasActiveFilters
        ? 'bg-slate-900 text-white dark:bg-amber-400 dark:text-slate-900'
        : 'bg-white text-slate-600 ring-1 ring-slate-200 hover:bg-slate-100 dark:bg-slate-800 dark:text-slate-300 dark:ring-slate-700'}"
    >
      All Notes
    </button>

    <button
      type="button"
      onclick={() => onUpdateFilter({ pinnedOnly: !filter.pinnedOnly })}
      class="flex items-center gap-1 rounded-lg px-2.5 py-1 font-medium transition {filter.pinnedOnly
        ? 'bg-amber-400 text-slate-900'
        : 'bg-white text-slate-600 ring-1 ring-slate-200 hover:bg-slate-100 dark:bg-slate-800 dark:text-slate-300 dark:ring-slate-700'}"
    >
      <Pin class="h-3 w-3" />
      <span>Pinned</span>
    </button>

    <button
      type="button"
      onclick={() => onUpdateFilter({ mirroredOnly: !filter.mirroredOnly })}
      class="flex items-center gap-1 rounded-lg px-2.5 py-1 font-medium transition {filter.mirroredOnly
        ? 'bg-blue-500 text-white'
        : 'bg-white text-slate-600 ring-1 ring-slate-200 hover:bg-slate-100 dark:bg-slate-800 dark:text-slate-300 dark:ring-slate-700'}"
    >
      <FileText class="h-3 w-3" />
      <span>Mirrored Docs</span>
    </button>

    <!-- Color Filters -->
    {#if distinct.colors.length > 0}
      <div class="mx-1 h-4 w-px bg-slate-200 dark:bg-slate-700"></div>
      <div class="flex items-center gap-1.5">
        {#each distinct.colors as color (color)}
          <button
            type="button"
            title="Filter by {color}"
            onclick={() =>
              onUpdateFilter({
                colorHex: filter.colorHex === color ? null : color,
              })}
            class="h-4.5 w-4.5 rounded-full transition ring-offset-1 dark:ring-offset-slate-900 {filter.colorHex ===
            color
              ? 'scale-110 ring-2 ring-slate-900 dark:ring-amber-400'
              : 'ring-1 ring-black/20 hover:scale-110'}"
            style="background-color: {color}"
          ></button>
        {/each}
      </div>
    {/if}

    <!-- Active Program Filters -->
    {#if distinct.programs.length > 0}
      <div class="mx-1 h-4 w-px bg-slate-200 dark:bg-slate-700"></div>
      {#each distinct.programs as prog (prog.exe)}
        <button
          type="button"
          onclick={() =>
            onUpdateFilter({
              appExe: filter.appExe === prog.exe ? null : prog.exe,
            })}
          class="rounded-lg px-2.5 py-1 font-medium transition {filter.appExe ===
          prog.exe
            ? 'bg-indigo-600 text-white'
            : 'bg-white text-slate-600 ring-1 ring-slate-200 hover:bg-slate-100 dark:bg-slate-800 dark:text-slate-300 dark:ring-slate-700'}"
        >
          {prog.friendlyName}
        </button>
      {/each}
    {/if}

    <!-- Tag Filters -->
    {#if distinct.tags.length > 0}
      <div class="mx-1 h-4 w-px bg-slate-200 dark:bg-slate-700"></div>
      {#each distinct.tags as tag (tag)}
        <button
          type="button"
          onclick={() =>
            onUpdateFilter({ tag: filter.tag === tag ? null : tag })}
          class="rounded-lg px-2 py-1 font-medium transition {filter.tag === tag
            ? 'bg-emerald-600 text-white'
            : 'bg-white text-slate-600 ring-1 ring-slate-200 hover:bg-slate-100 dark:bg-slate-800 dark:text-slate-300 dark:ring-slate-700'}"
        >
          #{tag}
        </button>
      {/each}
    {/if}

    {#if hasActiveFilters}
      <button
        type="button"
        onclick={onResetFilters}
        class="flex items-center gap-1 rounded-lg px-2 py-1 text-slate-500 hover:bg-slate-200/70 hover:text-slate-800 dark:text-slate-400 dark:hover:bg-slate-800 dark:hover:text-slate-200"
      >
        <RotateCcw class="h-3 w-3" />
        <span>Reset</span>
      </button>
    {/if}

    <!-- Group By Selector (Program / Date) -->
    <div class="ml-auto flex items-center gap-1 rounded-lg border border-slate-200 bg-white p-0.5 dark:border-slate-700 dark:bg-slate-800">
      <span class="px-1.5 text-[10px] font-semibold uppercase tracking-wider text-slate-400">
        Group:
      </span>
      <button
        type="button"
        onclick={() => onGroupByChange("none")}
        class="rounded px-2 py-0.5 text-[11px] font-medium transition {groupBy === 'none'
          ? 'bg-slate-900 text-white dark:bg-amber-400 dark:text-slate-900'
          : 'text-slate-500 hover:text-slate-800 dark:text-slate-300'}"
      >
        Flat
      </button>
      <button
        type="button"
        onclick={() => onGroupByChange("program")}
        class="rounded px-2 py-0.5 text-[11px] font-medium transition {groupBy === 'program'
          ? 'bg-slate-900 text-white dark:bg-amber-400 dark:text-slate-900'
          : 'text-slate-500 hover:text-slate-800 dark:text-slate-300'}"
      >
        Program
      </button>
      <button
        type="button"
        onclick={() => onGroupByChange("date")}
        class="rounded px-2 py-0.5 text-[11px] font-medium transition {groupBy === 'date'
          ? 'bg-slate-900 text-white dark:bg-amber-400 dark:text-slate-900'
          : 'text-slate-500 hover:text-slate-800 dark:text-slate-300'}"
      >
        Date
      </button>
    </div>
  </div>
</section>
