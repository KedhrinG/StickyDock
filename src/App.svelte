<script lang="ts">
  import { onMount } from "svelte";
  import DockView from "./routes/DockView.svelte";
  import NoteView from "./routes/NoteView.svelte";
  import LockView from "./routes/LockView.svelte";
  import TrayPopupView from "./routes/TrayPopupView.svelte";
  import { api } from "./lib/api/tauri";
  import { notesStore } from "./lib/stores/notes.svelte";
  import { vaultStore } from "./lib/stores/vault.svelte";

  type RouteState =
    | { name: "dock" }
    | { name: "lock" }
    | { name: "popup" }
    | { name: "note"; noteId: string };

  function parseHash(): RouteState {
    const hash = window.location.hash.replace(/^#/, "");
    if (hash.startsWith("/note/")) {
      const noteId = decodeURIComponent(hash.slice("/note/".length));
      if (noteId) return { name: "note", noteId };
    }
    if (hash === "/lock") {
      return { name: "lock" };
    }
    if (hash === "/popup") {
      return { name: "popup" };
    }
    return { name: "dock" };
  }

  let route = $state<RouteState>(parseHash());
  let gateChecked = $state(false);
  let appTheme = $state<"system" | "light" | "dark">("system");
  let osPrefersDark = $state(
    typeof window !== "undefined"
      ? window.matchMedia("(prefers-color-scheme: dark)").matches
      : false,
  );

  const effectiveDark = $derived(
    appTheme === "dark" || (appTheme === "system" && osPrefersDark),
  );

  $effect(() => {
    const isDark = effectiveDark;
    document.documentElement.classList.toggle("dark", isDark);
    document.documentElement.style.colorScheme = isDark ? "dark" : "light";
  });

  $effect(() => {
    const isNote = route.name === "note";
    const isPopup = route.name === "popup";
    document.documentElement.classList.toggle("is-floating-note", isNote);
    document.body.classList.toggle("is-floating-note", isNote);
    document.documentElement.classList.toggle("is-tray-popup", isPopup);
    document.body.classList.toggle("is-tray-popup", isPopup);
  });

  function navigateTo(hash: string) {
    window.location.hash = hash;
  }

  onMount(() => {
    const mq = window.matchMedia("(prefers-color-scheme: dark)");
    osPrefersDark = mq.matches;
    const onSchemeChange = (e: MediaQueryListEvent) => {
      osPrefersDark = e.matches;
    };
    mq.addEventListener("change", onSchemeChange);

    const onHashChange = () => {
      route = parseHash();
    };
    window.addEventListener("hashchange", onHashChange);

    const unlisteners: Array<() => void> = [];
    void (async () => {
      try {
        const status = await vaultStore.refresh();
        if (status.isLocked && route.name !== "lock" && route.name !== "popup") {
          navigateTo("#/lock");
        } else if (!status.isLocked) {
          const cfg = await api.getSettings().catch(() => null);
          if (cfg) {
            appTheme = cfg.appTheme;
          }
        }
      } finally {
        gateChecked = true;
      }

      unlisteners.push(
        await api.onSettingsChanged((next) => {
          appTheme = next.appTheme;
        }),
        await api.onVaultLocked(() => {
          notesStore.notes = [];
          notesStore.distinct = { colors: [], tags: [], programs: [] };
          void vaultStore.refresh();
          if (route.name !== "note" && route.name !== "popup") {
            navigateTo("#/lock");
          }
        }),
        await api.onVaultUnlocked(() => {
          void vaultStore.refresh();
          void api.getSettings().then((cfg) => {
            appTheme = cfg.appTheme;
          }).catch(() => null);
          if (route.name === "lock") {
            navigateTo("#/dock");
          }
        }),
        await api.onVaultStatusChanged((next) => {
          vaultStore.status = next;
        }),
      );
    })();

    return () => {
      mq.removeEventListener("change", onSchemeChange);
      window.removeEventListener("hashchange", onHashChange);
      for (const unlisten of unlisteners) {
        unlisten();
      }
    };
  });
</script>

{#if !gateChecked && route.name !== "note" && route.name !== "popup"}
  <div class="flex h-full items-center justify-center bg-slate-950 text-xs text-slate-400">
    Checking vault status...
  </div>
{:else if route.name === "note"}
  <NoteView noteId={route.noteId} />
{:else if route.name === "popup"}
  <TrayPopupView />
{:else if route.name === "lock"}
  <LockView
    onUnlocked={() => {
      void vaultStore.refresh();
      navigateTo("#/dock");
      if (!vaultStore.status?.encrypted) {
        void api.toggleAllNotes();
      }
    }}
  />
{:else}
  <DockView onLockNavigate={() => navigateTo("#/lock")} />
{/if}
