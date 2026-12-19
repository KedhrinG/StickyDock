<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import { AppWindow, ArrowDownToLine, Plus, StickyNote } from "lucide-svelte";
  import { api } from "../lib/api/tauri";
  import type {
    ActiveProgramInfo,
    AppSettings,
    GoogleAuthStatus,
    Note,
    NoteWithWindowState,
    SyncReport,
    ThemePreset,
    UpdateCheckResult,
  } from "../lib/api/types";
  import { notesStore } from "../lib/stores/notes.svelte";
  import { settingsStore } from "../lib/stores/settings.svelte";
  import { vaultStore } from "../lib/stores/vault.svelte";
  import DockHeader from "../lib/components/DockHeader.svelte";
  import DockFilters, { type DockGroupBy } from "../lib/components/DockFilters.svelte";
  import NoteCard from "../lib/components/NoteCard.svelte";
  import SettingsModal from "../lib/components/SettingsModal.svelte";
  import AboutModal from "../lib/components/AboutModal.svelte";
  import ThemePresetsModal from "../lib/components/ThemePresetsModal.svelte";
  import ConflictModal from "../lib/components/ConflictModal.svelte";
  import UpdateNotesTooltip from "../lib/components/UpdateNotesTooltip.svelte";

  interface Props {
    onLockNavigate: () => void;
  }

  let { onLockNavigate }: Props = $props();

  let searchInput = $state("");
  let groupBy = $state<DockGroupBy>("none");
  let lastProgram = $state<ActiveProgramInfo | null>(null);
  let googleAuth = $state<GoogleAuthStatus>({
    signedIn: false,
    email: null,
    hasClientId: false,
    hasBuiltinClient: false,
    hasAuthBroker: false,
    ready: false,
  });
  let syncing = $state(false);
  let syncNotice = $state<string | null>(null);
  let conflictNote = $state<Note | null>(null);
  let showSettings = $state(false);
  let showAbout = $state(false);
  let showThemes = $state(false);
  let availableUpdate = $state<UpdateCheckResult | null>(null);
  let updateDismissed = $state(false);
  let updateInstalling = $state(false);
  let updateProgressPct = $state<number | null>(null);
  let updateBannerErr = $state<string | null>(null);
  let searchTimer: ReturnType<typeof setTimeout> | undefined;
  let updateCheckTimer: ReturnType<typeof setTimeout> | undefined;
  const unlisteners: Array<() => void> = [];

  interface NoteGroup {
    key: string;
    label: string;
    notes: NoteWithWindowState[];
  }

  function dateBucketLabel(unixSecs: number): string {
    const now = new Date();
    const startOfToday = new Date(now.getFullYear(), now.getMonth(), now.getDate()).getTime() / 1000;
    const startOfYesterday = startOfToday - 86400;
    const startOfWeek = startOfToday - 6 * 86400;
    const startOfMonth = startOfToday - 29 * 86400;

    if (unixSecs >= startOfToday) return "Today";
    if (unixSecs >= startOfYesterday) return "Yesterday";
    if (unixSecs >= startOfWeek) return "This Week";
    if (unixSecs >= startOfMonth) return "This Month";
    return "Older";
  }

  const groupedNotes = $derived.by((): NoteGroup[] => {
    const list = notesStore.notes;
    if (groupBy === "none") {
      return [{ key: "all", label: "", notes: list }];
    }

    if (groupBy === "date") {
      const order = ["Today", "Yesterday", "This Week", "This Month", "Older"];
      const map = new Map<string, NoteWithWindowState[]>();
      for (const n of list) {
        const label = dateBucketLabel(n.updatedAt);
        const arr = map.get(label) ?? [];
        arr.push(n);
        map.set(label, arr);
      }
      return order
        .filter((k) => map.has(k))
        .map((k) => ({ key: k, label: k, notes: map.get(k)! }));
    }

    // groupBy === "program"
    const map = new Map<string, { label: string; notes: NoteWithWindowState[] }>();
    for (const n of list) {
      const key = n.appExe ? n.appExe.toLowerCase() : "__unassigned__";
      const label = n.appFriendlyName || n.appExe || "General / Unassigned";
      const bucket = map.get(key) ?? { label, notes: [] };
      bucket.notes.push(n);
      map.set(key, bucket);
    }
    return Array.from(map.entries())
      .sort(([ka, a], [kb, b]) => {
        if (ka === "__unassigned__") return 1;
        if (kb === "__unassigned__") return -1;
        return a.label.localeCompare(b.label);
      })
      .map(([key, v]) => ({ key, label: v.label, notes: v.notes }));
  });

  onMount(async () => {
    await Promise.all([
      settingsStore.load(),
      notesStore.refresh(),
      settingsStore.refreshStatus(),
      api.getLastActiveProgram().then((p) => {
        lastProgram = p;
      }),
      api.getGoogleAuthStatus().then((g) => {
        googleAuth = g;
      }),
    ]);

    unlisteners.push(
      await api.onNotesChanged(() => {
        void notesStore.refresh();
        void settingsStore.refreshStatus();
      }),
      await api.onSettingsChanged((next) => {
        settingsStore.settings = next;
      }),
      await api.onVaultLocked(() => {
        onLockNavigate();
      }),
      await api.onPresetsChanged(() => {
        void settingsStore.refreshPresets();
      }),
      await api.onTexturesChanged(() => {
        void settingsStore.refreshTextures();
      }),
      await api.onForegroundChanged((info) => {
        lastProgram = info;
      }),
      await api.onGoogleAuthChanged((g) => {
        googleAuth = g;
      }),
      await api.onSyncCompleted((report: SyncReport) => {
        void settingsStore.refreshStatus();
        if (report.pulled > 0 || report.conflicts > 0 || report.pushed > 0) {
          syncNotice = `Synced: ${report.pulled} pulled, ${report.pushed} pushed${report.conflicts ? `, ${report.conflicts} conflict(s)` : ""}`;
          setTimeout(() => (syncNotice = null), 3500);
        }
      }),
      await api.onSyncStatus((busy: boolean) => {
        syncing = busy;
      }),
      await api.onUpdaterProgress((ev) => {
        if (ev.percent !== null) {
          updateProgressPct = ev.percent;
        }
      }),
    );

    updateCheckTimer = setTimeout(() => {
      if (
        settingsStore.settings.localSyncFolder.trim() &&
        settingsStore.settings.autoSyncLocalFolder
      ) {
        void api.syncLocalFolderNow().catch(() => null);
      }
      void api
        .checkForUpdate()
        .then((res) => {
          if (res.available) {
            availableUpdate = res;
          }
        })
        .catch(() => null);
    }, 1500);
  });

  onDestroy(() => {
    if (searchTimer) clearTimeout(searchTimer);
    if (updateCheckTimer) clearTimeout(updateCheckTimer);
    for (const unlisten of unlisteners) {
      unlisten();
    }
  });

  async function handleBannerUpdateInstall() {
    updateBannerErr = null;
    updateInstalling = true;
    updateProgressPct = 0;
    try {
      await api.downloadAndInstallUpdate();
    } catch (err) {
      updateBannerErr = String(err);
      updateInstalling = false;
    }
  }

  function handleSearchInput(val: string) {
    searchInput = val;
    if (searchTimer) clearTimeout(searchTimer);
    searchTimer = setTimeout(() => {
      notesStore.setFilter({ query: val });
    }, 100);
  }

  async function handleNewNote() {
    await api.createNote(
      {
        isLightweight: settingsStore.settings.globalLightweightMode,
      },
      true,
    );
  }

  async function handleQuickCreatePreset(preset: ThemePreset) {
    await api.createNote(
      {
        colorHex: preset.colorHex,
        textureId: preset.textureId,
        fontFamily: preset.fontFamily,
        fontSize: preset.fontSize,
        opacity: preset.opacity,
        themePresetId: preset.id,
        isLightweight:
          preset.defaultLightweight ||
          settingsStore.settings.globalLightweightMode,
      },
      true,
    );
  }

  async function handleOpenSettings() {
    await Promise.all([
      settingsStore.refreshStatus(),
      vaultStore.refresh(),
    ]);
    showSettings = true;
  }

  async function handleSaveSettings(next: AppSettings) {
    await settingsStore.updateSettings(next);
  }

  async function handleTogglePin(note: NoteWithWindowState) {
    await api.updateNote(note.id, { isPinned: !note.isPinned });
  }

  async function handleSyncNow() {
    const hasFolder = Boolean(settingsStore.settings.localSyncFolder.trim());
    if (!googleAuth.signedIn && !hasFolder) {
      await handleOpenSettings();
      return;
    }
    syncing = true;
    syncNotice = null;
    try {
      if (hasFolder) {
        await api.syncLocalFolderNow();
      }
      if (googleAuth.signedIn) {
        await api.syncNow();
      }
      await Promise.all([notesStore.refresh(), settingsStore.refreshStatus()]);
    } catch (err) {
      syncNotice = `Sync failed: ${String(err)}`;
    } finally {
      syncing = false;
    }
  }
</script>

<div class="flex h-full flex-col bg-slate-100 text-slate-900 dark:bg-slate-950 dark:text-slate-100">
  <DockHeader
    searchQuery={searchInput}
    viewMode={settingsStore.settings.dockViewMode}
    lightweightMode={settingsStore.settings.globalLightweightMode}
    googleSignedIn={googleAuth.signedIn}
    syncConfigured={googleAuth.signedIn || Boolean(settingsStore.settings.localSyncFolder.trim())}
    {syncing}
    pendingSyncCount={settingsStore.status?.pendingSyncCount ?? 0}
    onSearchInput={handleSearchInput}
    onViewModeChange={(mode) =>
      void settingsStore.updateSettings({ dockViewMode: mode })}
    onToggleLightweight={() =>
      void settingsStore.updateSettings({
        globalLightweightMode: !settingsStore.settings.globalLightweightMode,
      })}
    onSyncNow={() => void handleSyncNow()}
    onNewNote={() => void handleNewNote()}
    onOpenSettings={() => void handleOpenSettings()}
    onOpenAbout={() => (showAbout = true)}
    onLockVault={() => void api.lockVaultNow()}
  />

  <DockFilters
    presets={settingsStore.presets}
    distinct={notesStore.distinct}
    filter={notesStore.filter}
    {groupBy}
    onQuickCreatePreset={(p) => void handleQuickCreatePreset(p)}
    onOpenThemes={() => (showThemes = true)}
    onUpdateFilter={(patch) => notesStore.setFilter(patch)}
    onGroupByChange={(g) => (groupBy = g)}
    onResetFilters={() => {
      searchInput = "";
      notesStore.resetFilters();
    }}
  />

  {#if settingsStore.settings.autoCategorizeProgram && lastProgram}
    <div class="flex items-center gap-2 border-b border-indigo-200/60 bg-indigo-50/70 px-5 py-1.5 text-[11px] text-indigo-700 dark:border-indigo-900/40 dark:bg-indigo-950/30 dark:text-indigo-300">
      <AppWindow class="h-3.5 w-3.5 shrink-0" />
      <span>
        Auto-Categorize Active — Last external app:
        <strong>{lastProgram.friendlyName}</strong> ({lastProgram.exe})
      </span>
    </div>
  {/if}

  {#if availableUpdate?.available && !updateDismissed}
    <div class="flex flex-wrap items-center justify-between gap-2 border-b border-emerald-200/80 bg-emerald-50 px-5 py-2 text-xs text-emerald-900 dark:border-emerald-900/50 dark:bg-emerald-950/40 dark:text-emerald-200">
      <div class="flex items-center gap-2">
        <ArrowDownToLine class="h-3.5 w-3.5 shrink-0 text-emerald-600 dark:text-emerald-400" />
        <span>
          <strong>StickyDock v{availableUpdate.version}</strong> is available
          (running v{availableUpdate.currentVersion}).
          {#if updateBannerErr}
            <span class="ml-1 text-red-600 dark:text-red-400">({updateBannerErr})</span>
          {/if}
        </span>
      </div>
      <div class="flex items-center gap-2">
        <UpdateNotesTooltip
          version={availableUpdate.version}
          notes={availableUpdate.notes}
          align="right"
          placement="bottom"
        />
        <button
          type="button"
          disabled={updateInstalling}
          onclick={() => void handleBannerUpdateInstall()}
          class="rounded-lg bg-emerald-600 px-3 py-1 text-[11px] font-semibold text-white hover:bg-emerald-500 disabled:opacity-60"
        >
          {#if updateInstalling}
            Downloading{updateProgressPct !== null ? ` ${updateProgressPct}%` : "..."}
          {:else}
            Download & Install
          {/if}
        </button>
        <button
          type="button"
          disabled={updateInstalling}
          onclick={() => (updateDismissed = true)}
          class="rounded-lg px-2 py-1 text-[11px] font-medium text-emerald-700 hover:bg-emerald-200/60 dark:text-emerald-300 dark:hover:bg-emerald-900/50"
        >
          Later
        </button>
      </div>
    </div>
  {/if}

  {#if syncNotice}
    <div class="border-b border-blue-200/70 bg-blue-50 px-5 py-1.5 text-xs font-medium text-blue-700 dark:border-blue-900/50 dark:bg-blue-950/40 dark:text-blue-300">
      {syncNotice}
    </div>
  {/if}

  <main class="flex-1 overflow-y-auto px-5 py-4">
    {#if notesStore.notes.length === 0 && !notesStore.loading}
      <div
        class="mx-auto mt-14 flex max-w-md flex-col items-center rounded-2xl border border-dashed border-slate-300 bg-white/70 p-8 text-center dark:border-slate-800 dark:bg-slate-900/50"
      >
        <div
          class="mb-3 flex h-12 w-12 items-center justify-center rounded-2xl bg-amber-300/80 text-slate-900"
        >
          <StickyNote class="h-6 w-6" />
        </div>
        <h2 class="text-base font-bold text-slate-900 dark:text-slate-100">
          No sticky notes match
        </h2>
        <p class="mt-1 text-xs text-slate-500 dark:text-slate-400">
          Create a floating sticky note or click any Quick Create preset above. Press
          <kbd class="rounded bg-slate-200 px-1.5 py-0.5 font-mono text-[10px] dark:bg-slate-800">
            Ctrl+Alt+N
          </kbd>
          anytime.
        </p>
        <button
          type="button"
          onclick={() => void handleNewNote()}
          class="mt-4 flex items-center gap-1.5 rounded-xl bg-amber-400 px-4 py-2 text-xs font-semibold text-slate-900 hover:bg-amber-300"
        >
          <Plus class="h-4 w-4" />
          <span>Create First Sticky Note</span>
        </button>
      </div>
    {:else}
      <div class="space-y-6">
        {#each groupedNotes as group (group.key)}
          <section>
            {#if group.label}
              <div class="mb-2.5 flex items-center gap-2">
                <h2 class="text-xs font-bold uppercase tracking-wider text-slate-500 dark:text-slate-400">
                  {group.label}
                </h2>
                <span class="rounded-full bg-slate-200 px-2 py-0.5 text-[10px] font-semibold text-slate-600 dark:bg-slate-800 dark:text-slate-300">
                  {group.notes.length}
                </span>
              </div>
            {/if}

            {#if settingsStore.settings.dockViewMode === "masonry"}
              <div class="columns-1 gap-3.5 sm:columns-2 lg:columns-3 xl:columns-4">
                {#each group.notes as note (note.id)}
                  <NoteCard
                    {note}
                    viewMode="masonry"
                    globalLightweight={settingsStore.settings.globalLightweightMode}
                    customTextures={settingsStore.customTextures}
                    onOpen={(id) => void api.openNoteWindow(id)}
                    onTogglePin={(n) => void handleTogglePin(n)}
                    onToggleAutoSurface={(n) =>
                      void api.updateNote(n.id, { autoSurface: !n.autoSurface })}
                    onResetPosition={(id) => void api.resetNotePosition(id)}
                    onDuplicate={(id) => void api.duplicateNote(id, true)}
                    onDelete={(id) => void api.deleteNote(id)}
                    onReviewConflict={(n) => (conflictNote = n)}
                  />
                {/each}
              </div>
            {:else}
              <div class="mx-auto flex max-w-4xl flex-col gap-2">
                {#each group.notes as note (note.id)}
                  <NoteCard
                    {note}
                    viewMode="list"
                    globalLightweight={settingsStore.settings.globalLightweightMode}
                    customTextures={settingsStore.customTextures}
                    onOpen={(id) => void api.openNoteWindow(id)}
                    onTogglePin={(n) => void handleTogglePin(n)}
                    onToggleAutoSurface={(n) =>
                      void api.updateNote(n.id, { autoSurface: !n.autoSurface })}
                    onResetPosition={(id) => void api.resetNotePosition(id)}
                    onDuplicate={(id) => void api.duplicateNote(id, true)}
                    onDelete={(id) => void api.deleteNote(id)}
                    onReviewConflict={(n) => (conflictNote = n)}
                  />
                {/each}
              </div>
            {/if}
          </section>
        {/each}
      </div>
    {/if}
  </main>

  {#if showSettings}
    <SettingsModal
      settings={settingsStore.settings}
      status={settingsStore.status}
      vaultStatus={vaultStore.status}
      onSave={handleSaveSettings}
      onVaultUpdated={async (next) => {
        vaultStore.status = next;
        await settingsStore.refreshStatus();
      }}
      onClose={() => (showSettings = false)}
    />
  {/if}

  {#if showAbout}
    <AboutModal onClose={() => (showAbout = false)} />
  {/if}

  {#if showThemes}
    <ThemePresetsModal
      presets={settingsStore.presets}
      customTextures={settingsStore.customTextures}
      onCreateNoteWithPreset={handleQuickCreatePreset}
      onClose={() => (showThemes = false)}
    />
  {/if}

  {#if conflictNote}
    <ConflictModal
      note={conflictNote}
      onResolved={async () => {
        conflictNote = null;
        await notesStore.refresh();
      }}
      onClose={() => (conflictNote = null)}
    />
  {/if}
</div>
