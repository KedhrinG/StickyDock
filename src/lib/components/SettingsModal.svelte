<script lang="ts">
  import { onDestroy, onMount, untrack } from "svelte";
  import {
    AlertCircle,
    AppWindow,
    ArrowDownToLine,
    Check,
    Cloud,
    Copy,
    Database,
    ExternalLink,
    Fingerprint,
    FolderOpen,
    KeyRound,
    Keyboard,
    Lock,
    LogOut,
    Plus,
    RefreshCw,
    RotateCcw,
    Shield,
    ShieldAlert,
    ShieldCheck,
    X,
  } from "lucide-svelte";
  import { api } from "../api/tauri";
  import type {
    ActiveProgramInfo,
    AppSettings,
    GoogleAuthStatus,
    SystemStatus,
    UpdateCheckResult,
    UpdaterAuthInfo,
    VaultStatus,
  } from "../api/types";

  interface Props {
    settings: AppSettings;
    status: SystemStatus | null;
    vaultStatus: VaultStatus | null;
    onSave: (next: AppSettings) => Promise<void>;
    onVaultUpdated: (next: VaultStatus) => Promise<void>;
    onClose: () => void;
  }

  let {
    settings,
    status,
    vaultStatus,
    onSave,
    onVaultUpdated,
    onClose,
  }: Props = $props();

  let draft = $state<AppSettings>(
    untrack(() => structuredClone($state.snapshot(settings))),
  );
  let saving = $state(false);
  let newExcludedExe = $state("");
  let lastProgram = $state<ActiveProgramInfo | null>(null);
  let googleAuth = $state<GoogleAuthStatus>({
    signedIn: false,
    email: null,
    hasClientId: false,
    hasBuiltinClient: false,
    hasAuthBroker: false,
    ready: false,
  });
  let googleBusy = $state(false);
  let googleSigningIn = $state(false);
  let googleSignInSeq = 0;
  let googleMsg = $state<string | null>(null);
  let googleErr = $state<string | null>(null);
  let showGoogleSetup = $state(false);
  let folderBusy = $state(false);
  let folderMsg = $state<string | null>(null);
  let folderErr = $state<string | null>(null);
  let launchOnStartup = $state(false);
  let startupBusy = $state(false);
  let resetPosBusy = $state(false);
  let resetPosMsg = $state<string | null>(null);

  let appVersion = $state("0.1.0");
  let updateChecking = $state(false);
  let updateInstalling = $state(false);
  let updateProgress = $state<number | null>(null);
  let updateResult = $state<UpdateCheckResult | null>(null);
  let updateErr = $state<string | null>(null);
  let updateMsg = $state<string | null>(null);
  let updaterAuth = $state<UpdaterAuthInfo>({
    hasSavedToken: false,
    hasGhCliToken: false,
  });
  let showPrivateTokenBox = $state(false);
  let privateTokenInput = $state("");
  let unlistenProgress: (() => void) | undefined;

  onMount(() => {
    void api.getLastActiveProgram().then((p) => {
      lastProgram = p;
    });
    void api.getGoogleAuthStatus().then((g) => {
      googleAuth = g;
      if (!g.ready && !draft.authBrokerUrl.trim() && !draft.googleClientId.trim()) {
        showGoogleSetup = false;
      }
    });
    void api.getLaunchOnStartup().then((enabled) => {
      launchOnStartup = enabled;
    });
    void api.getAppVersion().then((v) => {
      appVersion = v;
    });
    void api.getUpdaterTokenStatus().then((info) => {
      updaterAuth = info;
    });
    void api
      .onUpdaterProgress((ev) => {
        if (ev.percent !== null) {
          updateProgress = ev.percent;
        }
      })
      .then((fn) => {
        unlistenProgress = fn;
      });
  });

  onDestroy(() => {
    if (unlistenProgress) unlistenProgress();
    if (googleSigningIn) {
      void api.cancelGoogleSignIn();
    }
  });

  async function handleCheckUpdates() {
    updateErr = null;
    updateMsg = null;
    updateChecking = true;
    try {
      const res = await api.checkForUpdate();
      updateResult = res;
      if (res.available) {
        updateMsg = `Update v${res.version} is ready to download.`;
      } else {
        updateMsg = `You are up to date (v${res.currentVersion}).`;
      }
    } catch (err) {
      updateErr = formatErr(err);
    } finally {
      updateChecking = false;
    }
  }

  async function handleInstallUpdate() {
    updateErr = null;
    updateInstalling = true;
    updateProgress = 0;
    try {
      await api.downloadAndInstallUpdate();
    } catch (err) {
      updateErr = formatErr(err);
      updateInstalling = false;
    }
  }

  async function handleSavePrivateToken() {
    updateErr = null;
    updateMsg = null;
    try {
      const saved = await api.setUpdaterToken(privateTokenInput);
      updaterAuth = { ...updaterAuth, hasSavedToken: saved };
      privateTokenInput = "";
      updateMsg = "GitHub token saved securely in Windows Credential Manager.";
    } catch (err) {
      updateErr = formatErr(err);
    }
  }

  async function handleClearPrivateToken() {
    updateErr = null;
    updateMsg = null;
    const saved = await api.clearUpdaterToken();
    updaterAuth = { ...updaterAuth, hasSavedToken: saved };
    updateMsg = "GitHub updater token removed.";
  }

  async function handleToggleLaunchOnStartup(next: boolean) {
    startupBusy = true;
    try {
      launchOnStartup = await api.setLaunchOnStartup(next);
    } catch (err) {
      vaultError = formatErr(err);
    } finally {
      startupBusy = false;
    }
  }

  async function handleAppThemeChange(nextTheme: "system" | "light" | "dark") {
    draft.appTheme = nextTheme;
    await onSave($state.snapshot(draft));
  }

  async function handleResetAllPositions() {
    resetPosBusy = true;
    resetPosMsg = null;
    try {
      const count = await api.resetAllNotePositions();
      resetPosMsg =
        count > 0
          ? `Reset ${count} note window${count === 1 ? "" : "s"} onto your primary screen.`
          : "No notes to reset.";
    } finally {
      resetPosBusy = false;
    }
  }

  async function handleAutoLockImmediate(minutes: number) {
    draft.autoLockMinutes = minutes;
    vaultError = null;
    try {
      await api.setAutoLockMinutes(minutes);
      vaultSuccess =
        minutes > 0
          ? `Auto-lock armed: vault will lock after ${minutes} minute(s) of system inactivity.`
          : "Auto-lock idle timeout disabled (Win+L session lock still applies).";
    } catch (err) {
      vaultError = formatErr(err);
    }
  }

  async function handlePickSyncFolder() {
    folderErr = null;
    folderMsg = null;
    folderBusy = true;
    try {
      const picked = await api.pickLocalSyncFolder();
      if (picked) {
        draft.localSyncFolder = picked;
        const report = await api.syncLocalFolderNow();
        folderMsg = `Connected & synced (${report.pulled} pulled, ${report.pushed} pushed${report.conflicts ? `, ${report.conflicts} conflict(s)` : ""}).`;
      }
    } catch (err) {
      folderErr = formatErr(err);
    } finally {
      folderBusy = false;
    }
  }

  async function handleClearSyncFolder() {
    folderErr = null;
    folderMsg = null;
    const next = await api.clearLocalSyncFolder();
    draft.localSyncFolder = next.localSyncFolder;
  }

  async function handleFolderSyncNow() {
    folderErr = null;
    folderMsg = null;
    folderBusy = true;
    try {
      await api.saveSettings($state.snapshot(draft));
      const report = await api.syncLocalFolderNow();
      folderMsg = `Folder sync complete: ${report.pulled} pulled, ${report.pushed} pushed${report.conflicts ? `, ${report.conflicts} conflict(s)` : ""}.`;
    } catch (err) {
      folderErr = formatErr(err);
    } finally {
      folderBusy = false;
    }
  }

  async function handleGoogleSignIn() {
    const seq = ++googleSignInSeq;
    googleErr = null;
    googleMsg = null;
    googleSigningIn = true;
    googleBusy = true;
    try {
      // Save custom Auth Broker URL or Client ID if entered before launching login
      await api.saveSettings($state.snapshot(draft));
      if (seq !== googleSignInSeq) return;
      const nextAuth = await api.googleSignIn(
        draft.googleClientId,
        draft.googleClientSecret,
      );
      if (seq !== googleSignInSeq) return;
      googleAuth = nextAuth;
      googleMsg = `Connected as ${googleAuth.email ?? "Google Account"}.`;
      showGoogleSetup = false;
    } catch (err) {
      if (seq === googleSignInSeq) {
        googleErr = formatErr(err);
      }
    } finally {
      if (seq === googleSignInSeq) {
        googleSigningIn = false;
        googleBusy = false;
      }
    }
  }

  function handleCancelGoogleSignIn() {
    googleSignInSeq += 1;
    googleSigningIn = false;
    googleBusy = false;
    googleErr = null;
    googleMsg = "Google sign-in cancelled.";
    void api.cancelGoogleSignIn();
  }

  async function handleGoogleSignOut() {
    googleErr = null;
    googleMsg = null;
    googleAuth = await api.googleSignOut();
  }

  async function handleSyncFromSettings() {
    googleErr = null;
    googleMsg = null;
    googleBusy = true;
    try {
      const r = await api.syncNow();
      googleMsg = `Sync complete: ${r.pulled} pulled, ${r.pushed} pushed, ${r.conflicts} conflict(s).`;
    } catch (err) {
      googleErr = formatErr(err);
    } finally {
      googleBusy = false;
    }
  }

  async function handleEnableGoogleRecovery() {
    googleErr = null;
    googleMsg = null;
    googleBusy = true;
    try {
      const next = await api.enableGoogleRecovery();
      await onVaultUpdated(next);
      googleMsg = "Recovery key backed up to Google Drive appDataFolder.";
    } catch (err) {
      googleErr = formatErr(err);
    } finally {
      googleBusy = false;
    }
  }

  async function handleDisableGoogleRecovery() {
    googleErr = null;
    googleMsg = null;
    googleBusy = true;
    try {
      const next = await api.disableGoogleRecovery();
      await onVaultUpdated(next);
      googleMsg = "Google Account recovery slot removed.";
    } catch (err) {
      googleErr = formatErr(err);
    } finally {
      googleBusy = false;
    }
  }

  function addExcludedExe() {
    const cleaned = newExcludedExe.trim();
    newExcludedExe = "";
    if (!cleaned) return;
    if (draft.excludedApps.some((e) => e.toLowerCase() === cleaned.toLowerCase())) {
      return;
    }
    draft.excludedApps = [...draft.excludedApps, cleaned];
  }

  function removeExcludedExe(exe: string) {
    draft.excludedApps = draft.excludedApps.filter((e) => e !== exe);
  }

  function resetExcludedDefaults() {
    draft.excludedApps = [
      "explorer.exe",
      "ShellExperienceHost.exe",
      "SearchHost.exe",
    ];
  }

  // Vault security state
  let vaultBusy = $state(false);
  let vaultError = $state<string | null>(null);
  let vaultSuccess = $state<string | null>(null);

  let showEnableForm = $state(false);
  let newMasterPw = $state("");
  let confirmMasterPw = $state("");
  let revealedRecoveryPhrase = $state<string | null>(null);
  let phraseConfirmed = $state(false);
  let copiedPhrase = $state(false);

  let showChangePwForm = $state(false);
  let currentPwForChange = $state("");
  let nextPwForChange = $state("");
  let confirmPwForChange = $state("");

  let showDisableForm = $state(false);
  let disablePw = $state("");

  function formatErr(err: unknown): string {
    if (typeof err === "object" && err !== null && "message" in err) {
      return String((err as { message: unknown }).message);
    }
    return String(err);
  }

  async function handleSave() {
    saving = true;
    try {
      await onSave($state.snapshot(draft));
      onClose();
    } finally {
      saving = false;
    }
  }

  async function handleEnableEncryption() {
    vaultError = null;
    vaultSuccess = null;
    if (newMasterPw.length < 8) {
      vaultError = "Master password must be at least 8 characters.";
      return;
    }
    if (newMasterPw !== confirmMasterPw) {
      vaultError = "Passwords do not match.";
      return;
    }

    const pw = newMasterPw;
    newMasterPw = "";
    confirmMasterPw = "";
    vaultBusy = true;
    try {
      const res = await api.enableVaultEncryption(pw);
      revealedRecoveryPhrase = res.recoveryPhrase;
      phraseConfirmed = false;
      showEnableForm = false;
      await onVaultUpdated(res.status);
    } catch (err) {
      vaultError = formatErr(err);
    } finally {
      vaultBusy = false;
    }
  }

  async function handleEnrollPasskey() {
    vaultError = null;
    vaultSuccess = null;
    vaultBusy = true;
    try {
      const next = await api.enrollPasskey();
      await onVaultUpdated(next);
      vaultSuccess =
        next.passkeyKind === "webauthn_prf"
          ? "WebAuthn PRF Passkey enrolled."
          : "Windows Hello + DPAPI unlock enrolled.";
    } catch (err) {
      vaultError = formatErr(err);
    } finally {
      vaultBusy = false;
    }
  }

  async function handleRemovePasskey() {
    vaultError = null;
    vaultSuccess = null;
    vaultBusy = true;
    try {
      const next = await api.removePasskey();
      await onVaultUpdated(next);
      vaultSuccess = "Passkey / Windows Hello slot removed.";
    } catch (err) {
      vaultError = formatErr(err);
    } finally {
      vaultBusy = false;
    }
  }

  async function handleChangeMasterPassword() {
    vaultError = null;
    vaultSuccess = null;
    if (nextPwForChange.length < 8) {
      vaultError = "New master password must be at least 8 characters.";
      return;
    }
    if (nextPwForChange !== confirmPwForChange) {
      vaultError = "New passwords do not match.";
      return;
    }
    const cur = currentPwForChange;
    const nxt = nextPwForChange;
    currentPwForChange = "";
    nextPwForChange = "";
    confirmPwForChange = "";
    vaultBusy = true;
    try {
      const next = await api.changeMasterPassword(cur, nxt);
      await onVaultUpdated(next);
      showChangePwForm = false;
      vaultSuccess = "Master password updated.";
    } catch (err) {
      vaultError = formatErr(err);
    } finally {
      vaultBusy = false;
    }
  }

  async function handleDisableEncryption() {
    vaultError = null;
    vaultSuccess = null;
    const pw = disablePw;
    disablePw = "";
    vaultBusy = true;
    try {
      const next = await api.disableVaultEncryption(pw);
      await onVaultUpdated(next);
      showDisableForm = false;
      vaultSuccess = "Vault decrypted back to standard SQLite.";
    } catch (err) {
      vaultError = formatErr(err);
    } finally {
      vaultBusy = false;
    }
  }

  async function copyRecoveryPhrase() {
    if (!revealedRecoveryPhrase) return;
    await navigator.clipboard.writeText(revealedRecoveryPhrase);
    copiedPhrase = true;
    setTimeout(() => (copiedPhrase = false), 2000);
  }
</script>

<div class="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4 backdrop-blur-xs">
  <div
    class="flex max-h-[90vh] w-full max-w-2xl flex-col overflow-hidden rounded-2xl border border-slate-200 bg-white shadow-2xl dark:border-slate-700 dark:bg-slate-900"
  >
    <div
      class="flex items-center justify-between border-b border-slate-200 px-5 py-3.5 dark:border-slate-800"
    >
      <h2 class="text-base font-bold text-slate-900 dark:text-slate-100">
        StickyDock Settings
      </h2>
      {#if !revealedRecoveryPhrase || phraseConfirmed}
        <button
          type="button"
          onclick={onClose}
          class="rounded-lg p-1 text-slate-500 hover:bg-slate-100 dark:hover:bg-slate-800"
        >
          <X class="h-4 w-4" />
        </button>
      {/if}
    </div>

    <div class="flex-1 space-y-5 overflow-y-auto p-5 text-sm">
      <!-- Engine & SQLCipher Diagnostics -->
      {#if status}
        <div
          class="rounded-xl border border-emerald-200 bg-emerald-50/70 p-3.5 dark:border-emerald-900/60 dark:bg-emerald-950/30"
        >
          <div class="mb-1.5 flex items-center gap-2 text-xs font-bold uppercase tracking-wider text-emerald-700 dark:text-emerald-300">
            <Database class="h-4 w-4" />
            <span>Storage & Encryption Engine</span>
          </div>
          <div class="grid grid-cols-2 gap-2 text-xs text-slate-700 dark:text-slate-300">
            <div>SQLCipher: <span class="font-mono font-semibold">{status.cipherVersion || "Unavailable"}</span></div>
            <div>Journal Mode: <span class="font-mono font-semibold uppercase">{status.journalMode}</span></div>
            <div>Active Notes: <span class="font-semibold">{status.noteCount}</span></div>
            <div>Vault Mode: <span class="font-semibold">{status.isEncryptedVault ? "Encrypted (AES-256)" : "Unencrypted"}</span></div>
          </div>
        </div>
      {/if}

      <!-- Vault Encryption & Security -->
      <div class="space-y-3 rounded-xl border border-slate-200 p-4 dark:border-slate-800">
        <div class="flex flex-wrap items-center justify-between gap-2">
          <div class="flex items-center gap-2">
            {#if vaultStatus?.encrypted}
              <ShieldCheck class="h-4 w-4 text-emerald-500" />
              <h3 class="text-xs font-bold uppercase tracking-wider text-slate-800 dark:text-slate-100">
                Encrypted Vault Active
              </h3>
            {:else}
              <Shield class="h-4 w-4 text-amber-500" />
              <h3 class="text-xs font-bold uppercase tracking-wider text-slate-800 dark:text-slate-100">
                Local Vault Security
              </h3>
            {/if}
          </div>

          <span
            class="rounded-full px-2.5 py-0.5 text-[11px] font-semibold {vaultStatus?.encrypted
              ? 'bg-emerald-500/15 text-emerald-600 dark:text-emerald-300'
              : 'bg-slate-200 text-slate-600 dark:bg-slate-800 dark:text-slate-400'}"
          >
            {vaultStatus?.encrypted ? "AES-256 Envelope" : "Zero-Friction Mode"}
          </span>
        </div>

        <div class="flex items-start gap-2 rounded-lg border border-amber-500/35 bg-amber-500/10 p-2.5 text-[11px] leading-relaxed text-amber-800 dark:text-amber-200">
          <ShieldAlert class="mt-0.5 h-3.5 w-3.5 shrink-0 text-amber-600 dark:text-amber-400" />
          <span>
            <strong>Local-only encryption:</strong> Vault Lock only encrypts local files on this PC. If you use Folder Sync (OneDrive/Dropbox/shared folders) or Google Drive Sync, those synced copies are not encrypted and vault encryption does not carry across multiple machines because keys are stored locally.
          </span>
        </div>

        {#if vaultError}
          <div class="flex items-start gap-2 rounded-lg border border-red-500/40 bg-red-500/10 p-2.5 text-xs text-red-600 dark:text-red-300">
            <AlertCircle class="mt-0.5 h-3.5 w-3.5 shrink-0" />
            <span>{vaultError}</span>
          </div>
        {/if}

        {#if vaultSuccess}
          <div class="flex items-center gap-2 rounded-lg border border-emerald-500/40 bg-emerald-500/10 p-2.5 text-xs text-emerald-700 dark:text-emerald-300">
            <Check class="h-3.5 w-3.5 shrink-0" />
            <span>{vaultSuccess}</span>
          </div>
        {/if}

        {#if revealedRecoveryPhrase}
          <div class="space-y-3 rounded-xl border border-amber-400/60 bg-amber-50 p-4 dark:border-amber-500/40 dark:bg-amber-950/30">
            <div class="flex items-center justify-between">
              <span class="text-xs font-bold text-amber-900 dark:text-amber-200">
                Save Your 24-Word Zero-Knowledge Recovery Phrase
              </span>
              <button
                type="button"
                onclick={() => void copyRecoveryPhrase()}
                class="flex items-center gap-1 rounded-lg bg-amber-400/30 px-2 py-1 text-[11px] font-semibold text-amber-950 hover:bg-amber-400/50 dark:text-amber-100"
              >
                <Copy class="h-3 w-3" />
                <span>{copiedPhrase ? "Copied!" : "Copy"}</span>
              </button>
            </div>
            <p class="text-[11px] text-amber-800 dark:text-amber-300">
              This phrase is generated locally and never uploaded. Write it down safely — without it or your Master Password, encrypted notes cannot be recovered.
            </p>
            <div class="grid grid-cols-3 gap-1.5 sm:grid-cols-4">
              {#each revealedRecoveryPhrase.split(" ") as word, idx (idx)}
                <div class="rounded-md border border-amber-300/60 bg-white/80 px-2 py-1 font-mono text-[11px] text-slate-900 dark:border-amber-700/50 dark:bg-slate-900 dark:text-amber-100">
                  <span class="mr-1 opacity-50">{idx + 1}.</span>{word}
                </div>
              {/each}
            </div>
            <label class="flex cursor-pointer items-center gap-2 text-xs font-medium text-amber-950 dark:text-amber-100">
              <input type="checkbox" bind:checked={phraseConfirmed} class="h-4 w-4 accent-amber-500" />
              <span>I have stored my 24-word recovery phrase securely</span>
            </label>
            {#if phraseConfirmed}
              <button
                type="button"
                onclick={() => {
                  revealedRecoveryPhrase = null;
                  vaultSuccess = "Encrypted vault enabled and locked/protected cleanly.";
                }}
                class="rounded-lg bg-amber-400 px-3 py-1.5 text-xs font-semibold text-slate-900 hover:bg-amber-300"
              >
                Done
              </button>
            {/if}
          </div>
        {:else if !vaultStatus?.encrypted}
          {#if !showEnableForm}
            <p class="text-xs text-slate-500 dark:text-slate-400">
              Encrypt your entire local database with SQLCipher AES-256, Argon2id Master Password, Windows Hello / Passkey, and a 24-word recovery phrase.
            </p>
            <button
              type="button"
              onclick={() => {
                vaultError = null;
                showEnableForm = true;
              }}
              class="flex items-center gap-1.5 rounded-xl bg-amber-400 px-3.5 py-2 text-xs font-semibold text-slate-900 hover:bg-amber-300"
            >
              <Lock class="h-3.5 w-3.5" />
              <span>Enable Encrypted Vault</span>
            </button>
          {:else}
            <div class="space-y-2.5 rounded-xl border border-slate-200 bg-slate-50 p-3 dark:border-slate-700 dark:bg-slate-800/50">
              <div class="grid grid-cols-1 gap-2 sm:grid-cols-2">
                <input
                  type="password"
                  bind:value={newMasterPw}
                  disabled={vaultBusy}
                  placeholder="Master password (8+ chars)"
                  class="rounded-lg border border-slate-300 bg-white px-2.5 py-1.5 text-xs dark:border-slate-600 dark:bg-slate-900 dark:text-white"
                />
                <input
                  type="password"
                  bind:value={confirmMasterPw}
                  disabled={vaultBusy}
                  placeholder="Confirm master password"
                  class="rounded-lg border border-slate-300 bg-white px-2.5 py-1.5 text-xs dark:border-slate-600 dark:bg-slate-900 dark:text-white"
                />
              </div>
              <div class="flex items-center gap-2">
                <button
                  type="button"
                  disabled={vaultBusy}
                  onclick={() => void handleEnableEncryption()}
                  class="rounded-lg bg-amber-400 px-3 py-1.5 text-xs font-semibold text-slate-900 hover:bg-amber-300 disabled:opacity-50"
                >
                  {vaultBusy ? "Encrypting SQLite..." : "Encrypt Database Now"}
                </button>
                <button
                  type="button"
                  disabled={vaultBusy}
                  onclick={() => (showEnableForm = false)}
                  class="rounded-lg px-3 py-1.5 text-xs text-slate-500 hover:bg-slate-200 dark:hover:bg-slate-700"
                >
                  Cancel
                </button>
              </div>
            </div>
          {/if}
        {:else}
          <!-- Encrypted Vault Management -->
          <div class="space-y-3">
            <!-- Passkey / Windows Hello -->
            <div class="flex flex-wrap items-center justify-between gap-2 rounded-xl border border-slate-200 px-3 py-2.5 dark:border-slate-800">
              <div>
                <div class="flex items-center gap-1.5 text-xs font-semibold text-slate-800 dark:text-slate-100">
                  <Fingerprint class="h-4 w-4 text-amber-500" />
                  <span>Passkey / Windows Hello Unlock</span>
                </div>
                <div class="text-[11px] text-slate-500">
                  {#if vaultStatus.hasPasskeySlot}
                    Active via {vaultStatus.passkeyKind === "webauthn_prf" ? "Windows 11 WebAuthn PRF" : "Windows Hello + DPAPI"}
                  {:else}
                    WebAuthn API v{vaultStatus.authCapabilities.webauthnApiVersion} · Windows Hello {vaultStatus.authCapabilities.windowsHelloAvailable ? "Available" : "Unavailable"}
                  {/if}
                </div>
              </div>

              {#if vaultStatus.hasPasskeySlot}
                <button
                  type="button"
                  disabled={vaultBusy}
                  onclick={() => void handleRemovePasskey()}
                  class="rounded-lg border border-red-500/40 px-2.5 py-1 text-xs font-medium text-red-600 hover:bg-red-500/10 dark:text-red-300"
                >
                  Remove
                </button>
              {:else}
                <button
                  type="button"
                  disabled={vaultBusy}
                  onclick={() => void handleEnrollPasskey()}
                  class="rounded-lg bg-slate-900 px-3 py-1 text-xs font-semibold text-white hover:bg-slate-800 dark:bg-amber-400 dark:text-slate-900 dark:hover:bg-amber-300"
                >
                  {vaultBusy ? "Verifying..." : "Enroll Passkey / Hello"}
                </button>
              {/if}
            </div>

            <!-- On-Disk SQLCipher Proof -->
            <div class="rounded-xl border border-emerald-500/30 bg-emerald-500/5 px-3 py-2 text-[11px] text-emerald-800 dark:text-emerald-200">
              <div class="flex items-center justify-between gap-2 font-semibold">
                <span>
                  {vaultStatus.dbHeaderEncrypted
                    ? "On-Disk Proof: SQLCipher Ciphertext Verified (No SQLite Plaintext Header)"
                    : "Database encryption pending verification"}
                </span>
                <button
                  type="button"
                  onclick={() => void api.lockVaultNow()}
                  class="shrink-0 rounded-lg bg-amber-400 px-2.5 py-0.5 text-[10px] font-bold text-slate-900 hover:bg-amber-300"
                >
                  Lock Now (Test)
                </button>
              </div>
              {#if vaultStatus.dbPathDisplay}
                <div class="mt-0.5 truncate font-mono text-[10px] opacity-75">
                  {vaultStatus.dbPathDisplay}
                </div>
              {/if}
            </div>

            <!-- Auto-Lock Idle Timeout (arms immediately) -->
            <div class="flex items-center justify-between gap-3 rounded-xl border border-slate-200 px-3 py-2.5 dark:border-slate-800">
              <div>
                <div class="text-xs font-semibold text-slate-800 dark:text-slate-100">
                  Auto-Lock Idle Timeout
                </div>
                <div class="text-[11px] text-slate-500">
                  {draft.autoLockMinutes > 0
                    ? `Armed: locks vault after ${draft.autoLockMinutes}m of keyboard/mouse idle & on Win+L`
                    : "Locks immediately on Windows lock (Win+L)"}
                </div>
              </div>
              <select
                value={draft.autoLockMinutes}
                onchange={(e) => void handleAutoLockImmediate(Number(e.currentTarget.value))}
                class="rounded-lg border border-slate-200 bg-slate-50 px-2.5 py-1 text-xs dark:border-slate-700 dark:bg-slate-800 dark:text-slate-100"
              >
                <option value={0}>Never</option>
                <option value={1}>1 minute</option>
                <option value={5}>5 minutes</option>
                <option value={15}>15 minutes</option>
                <option value={30}>30 minutes</option>
                <option value={60}>60 minutes</option>
              </select>
            </div>

            <!-- Action Buttons: Change Password & Disable Encryption -->
            <div class="flex flex-wrap gap-2">
              <button
                type="button"
                onclick={() => {
                  showChangePwForm = !showChangePwForm;
                  showDisableForm = false;
                }}
                class="flex items-center gap-1.5 rounded-lg border border-slate-200 px-3 py-1.5 text-xs font-medium text-slate-700 hover:bg-slate-50 dark:border-slate-700 dark:text-slate-200 dark:hover:bg-slate-800"
              >
                <KeyRound class="h-3.5 w-3.5" />
                <span>Change Master Password</span>
              </button>

              <button
                type="button"
                onclick={() => {
                  showDisableForm = !showDisableForm;
                  showChangePwForm = false;
                }}
                class="flex items-center gap-1.5 rounded-lg border border-red-500/30 px-3 py-1.5 text-xs font-medium text-red-600 hover:bg-red-500/10 dark:text-red-300"
              >
                <ShieldAlert class="h-3.5 w-3.5" />
                <span>Disable Encryption</span>
              </button>
            </div>

            {#if showChangePwForm}
              <div class="space-y-2 rounded-xl border border-slate-200 bg-slate-50 p-3 dark:border-slate-700 dark:bg-slate-800/50">
                <div class="grid grid-cols-1 gap-2 sm:grid-cols-3">
                  <input
                    type="password"
                    bind:value={currentPwForChange}
                    placeholder="Current password"
                    class="rounded-lg border border-slate-300 bg-white px-2.5 py-1.5 text-xs dark:border-slate-600 dark:bg-slate-900 dark:text-white"
                  />
                  <input
                    type="password"
                    bind:value={nextPwForChange}
                    placeholder="New password (8+)"
                    class="rounded-lg border border-slate-300 bg-white px-2.5 py-1.5 text-xs dark:border-slate-600 dark:bg-slate-900 dark:text-white"
                  />
                  <input
                    type="password"
                    bind:value={confirmPwForChange}
                    placeholder="Confirm new"
                    class="rounded-lg border border-slate-300 bg-white px-2.5 py-1.5 text-xs dark:border-slate-600 dark:bg-slate-900 dark:text-white"
                  />
                </div>
                <button
                  type="button"
                  disabled={vaultBusy}
                  onclick={() => void handleChangeMasterPassword()}
                  class="rounded-lg bg-amber-400 px-3 py-1.5 text-xs font-semibold text-slate-900 hover:bg-amber-300"
                >
                  Update Password
                </button>
              </div>
            {/if}

            {#if showDisableForm}
              <div class="space-y-2 rounded-xl border border-red-500/30 bg-red-500/5 p-3">
                <p class="text-[11px] text-red-600 dark:text-red-300">
                  Enter your Master Password to decrypt the SQLite database back to plaintext.
                </p>
                <div class="flex gap-2">
                  <input
                    type="password"
                    bind:value={disablePw}
                    placeholder="Confirm master password"
                    class="flex-1 rounded-lg border border-slate-300 bg-white px-2.5 py-1.5 text-xs dark:border-slate-600 dark:bg-slate-900 dark:text-white"
                  />
                  <button
                    type="button"
                    disabled={vaultBusy || !disablePw}
                    onclick={() => void handleDisableEncryption()}
                    class="rounded-lg bg-red-600 px-3 py-1.5 text-xs font-semibold text-white hover:bg-red-500 disabled:opacity-50"
                  >
                    Decrypt Vault
                  </button>
                </div>
              </div>
            {/if}
          </div>
        {/if}
      </div>

      <!-- General Behavior -->
      <div class="space-y-2.5">
        <h3 class="text-xs font-bold uppercase tracking-wider text-slate-500 dark:text-slate-400">
          Window & Behavior
        </h3>

        <div class="flex flex-wrap items-center justify-between gap-2 rounded-xl border border-slate-200 px-3.5 py-2.5 dark:border-slate-800">
          <div>
            <div class="font-medium text-slate-900 dark:text-slate-100">
              App Appearance
            </div>
            <div class="text-xs text-slate-500">
              Controls Dock, Settings, Tray Quick View &amp; Lock Screen theme
            </div>
          </div>
          <div class="inline-flex rounded-lg border border-slate-200 bg-slate-100 p-0.5 text-xs font-medium dark:border-slate-700 dark:bg-slate-800">
            {#each [
              { id: "system", label: "Match OS" },
              { id: "light", label: "Light" },
              { id: "dark", label: "Dark" },
            ] as opt (opt.id)}
              <button
                type="button"
                onclick={() =>
                  void handleAppThemeChange(opt.id as "system" | "light" | "dark")}
                class="rounded-md px-2.5 py-1 transition {draft.appTheme === opt.id
                  ? 'bg-amber-400 font-semibold text-slate-900'
                  : 'text-slate-600 hover:text-slate-900 dark:text-slate-300 dark:hover:text-white'}"
              >
                {opt.label}
              </button>
            {/each}
          </div>
        </div>

        <div class="flex flex-wrap items-center justify-between gap-2 rounded-xl border border-slate-200 px-3.5 py-2.5 dark:border-slate-800">
          <div>
            <div class="font-medium text-slate-900 dark:text-slate-100">
              Recover Off-Screen Notes
            </div>
            <div class="text-xs text-slate-500">
              {resetPosMsg ?? "Monitors change automatically; click to cascade all notes back onto your primary display"}
            </div>
          </div>
          <button
            type="button"
            disabled={resetPosBusy}
            onclick={() => void handleResetAllPositions()}
            class="inline-flex items-center gap-1.5 rounded-lg border border-slate-200 bg-white px-3 py-1.5 text-xs font-semibold text-slate-700 hover:bg-slate-50 disabled:opacity-50 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-200 dark:hover:bg-slate-700"
          >
            <RotateCcw class="h-3.5 w-3.5" />
            <span>{resetPosBusy ? "Resetting..." : "Reset All Positions"}</span>
          </button>
        </div>

        <label
          class="flex cursor-pointer items-center justify-between rounded-xl border border-slate-200 px-3.5 py-2.5 dark:border-slate-800"
        >
          <div>
            <div class="font-medium text-slate-900 dark:text-slate-100">
              Start StickyDock When Windows Boots
            </div>
            <div class="text-xs text-slate-500">
              Launches quietly into the Windows System Tray on sign-in
            </div>
          </div>
          <input
            type="checkbox"
            checked={launchOnStartup}
            disabled={startupBusy}
            onchange={(e) => void handleToggleLaunchOnStartup(e.currentTarget.checked)}
            class="h-4 w-4 accent-amber-400"
          />
        </label>

        <label
          class="flex cursor-pointer items-center justify-between rounded-xl border border-slate-200 px-3.5 py-2.5 dark:border-slate-800"
        >
          <div>
            <div class="font-medium text-slate-900 dark:text-slate-100">
              Show Floating Notes in Windows Taskbar &amp; Alt+Tab
            </div>
            <div class="text-xs text-slate-500">
              Give each open sticky note its own Taskbar icon and Alt+Tab entry using its note title
            </div>
          </div>
          <input
            type="checkbox"
            bind:checked={draft.showNotesInTaskbar}
            class="h-4 w-4 accent-amber-400"
          />
        </label>

        <label
          class="flex cursor-pointer items-center justify-between rounded-xl border border-slate-200 px-3.5 py-2.5 dark:border-slate-800"
        >
          <div>
            <div class="font-medium text-slate-900 dark:text-slate-100">
              Minimize Dock to System Tray on Close
            </div>
            <div class="text-xs text-slate-500">
              Keep StickyDock running with 0% CPU idle footprint
            </div>
          </div>
          <input
            type="checkbox"
            bind:checked={draft.minimizeToTray}
            class="h-4 w-4 accent-amber-400"
          />
        </label>

        <label
          class="flex cursor-pointer items-center justify-between rounded-xl border border-slate-200 px-3.5 py-2.5 dark:border-slate-800"
        >
          <div>
            <div class="font-medium text-slate-900 dark:text-slate-100">
              Global Super Lightweight Mode
            </div>
            <div class="text-xs text-slate-500">
              Render plain-text notes with zero rich editor overhead
            </div>
          </div>
          <input
            type="checkbox"
            bind:checked={draft.globalLightweightMode}
            class="h-4 w-4 accent-amber-400"
          />
        </label>

        <label
          class="flex cursor-pointer items-center justify-between rounded-xl border border-slate-200 px-3.5 py-2.5 dark:border-slate-800"
        >
          <div>
            <div class="font-medium text-slate-900 dark:text-slate-100">
              Auto-Hide Note Formatting Toolbar
            </div>
            <div class="text-xs text-slate-500">
              Automatically tuck away the rich formatting bar when you click outside a sticky note
            </div>
          </div>
          <input
            type="checkbox"
            bind:checked={draft.autoHideFormatToolbar}
            class="h-4 w-4 accent-amber-400"
          />
        </label>

        <div class="rounded-xl border border-slate-200 px-3.5 py-2.5 dark:border-slate-800">
          <label class="flex cursor-pointer items-center justify-between">
            <div>
              <div class="font-medium text-slate-900 dark:text-slate-100">
                Auto-Compress Pasted/Dropped Images to WebP
              </div>
              <div class="text-xs text-slate-500">
                Reduces local cache & cloud sync footprint without noticeable quality loss
              </div>
            </div>
            <input
              type="checkbox"
              bind:checked={draft.compressImagesToWebp}
              class="h-4 w-4 accent-amber-400"
            />
          </label>
          {#if draft.compressImagesToWebp}
            <div class="mt-2.5 flex items-center gap-3 text-xs text-slate-600 dark:text-slate-300">
              <span>WebP Quality:</span>
              <input
                type="range"
                min="0.6"
                max="0.95"
                step="0.05"
                bind:value={draft.webpQuality}
                class="flex-1 accent-amber-400"
              />
              <span class="w-9 text-right font-mono font-semibold">
                {Math.round(draft.webpQuality * 100)}%
              </span>
            </div>
          {/if}
        </div>
      </div>

      <!-- Active Program Awareness (Win32 SetWinEventHook) -->
      <div class="space-y-2.5 rounded-xl border border-slate-200 p-4 dark:border-slate-800">
        <div class="flex flex-wrap items-center justify-between gap-2">
          <div class="flex items-center gap-2">
            <AppWindow class="h-4 w-4 text-indigo-500" />
            <h3 class="text-xs font-bold uppercase tracking-wider text-slate-800 dark:text-slate-100">
              Active Program Awareness
            </h3>
          </div>
          {#if lastProgram}
            <span class="rounded-full bg-indigo-500/15 px-2 py-0.5 text-[10px] font-semibold text-indigo-600 dark:text-indigo-300">
              Last App: {lastProgram.friendlyName} ({lastProgram.exe})
            </span>
          {/if}
        </div>

        <label class="flex cursor-pointer items-center justify-between rounded-xl border border-slate-200 px-3 py-2 dark:border-slate-800">
          <div>
            <div class="text-xs font-semibold text-slate-900 dark:text-slate-100">
              Auto-Categorize New Notes
            </div>
            <div class="text-[11px] text-slate-500">
              Automatically tag new notes with the previously focused Windows program
            </div>
          </div>
          <input
            type="checkbox"
            bind:checked={draft.autoCategorizeProgram}
            class="h-4 w-4 accent-amber-400"
          />
        </label>

        <label class="flex cursor-pointer items-center justify-between rounded-xl border border-slate-200 px-3 py-2 dark:border-slate-800">
          <div>
            <div class="text-xs font-semibold text-slate-900 dark:text-slate-100">
              Context-Aware Auto-Surface
            </div>
            <div class="text-[11px] text-slate-500">
              Show program-linked notes when switching into that app and softly hide them when switching away
            </div>
          </div>
          <input
            type="checkbox"
            bind:checked={draft.contextAutoSurface}
            class="h-4 w-4 accent-amber-400"
          />
        </label>

        <div class="space-y-2 pt-1">
          <div class="flex items-center justify-between text-xs">
            <span class="font-semibold text-slate-700 dark:text-slate-300">
              Excluded Processes
            </span>
            <button
              type="button"
              onclick={resetExcludedDefaults}
              class="text-[11px] text-amber-600 hover:underline dark:text-amber-400"
            >
              Reset Defaults
            </button>
          </div>
          <div class="flex flex-wrap gap-1.5">
            {#each draft.excludedApps as exe (exe)}
              <span class="inline-flex items-center gap-1 rounded-md bg-slate-100 px-2 py-0.5 font-mono text-[11px] text-slate-700 dark:bg-slate-800 dark:text-slate-300">
                {exe}
                <button
                  type="button"
                  onclick={() => removeExcludedExe(exe)}
                  class="opacity-60 hover:text-red-500 hover:opacity-100"
                >
                  <X class="h-3 w-3" />
                </button>
              </span>
            {/each}
          </div>
          <div class="flex gap-1.5">
            <input
              type="text"
              bind:value={newExcludedExe}
              placeholder="e.g. Taskmgr.exe"
              onkeydown={(e) => {
                if (e.key === "Enter") {
                  e.preventDefault();
                  addExcludedExe();
                }
              }}
              class="flex-1 rounded-lg border border-slate-200 bg-slate-50 px-2.5 py-1 font-mono text-xs dark:border-slate-700 dark:bg-slate-800 dark:text-white"
            />
            <button
              type="button"
              onclick={addExcludedExe}
              class="flex items-center gap-1 rounded-lg bg-slate-900 px-2.5 py-1 text-xs font-semibold text-white hover:bg-slate-800 dark:bg-amber-400 dark:text-slate-900"
            >
              <Plus class="h-3.5 w-3.5" />
              <span>Add</span>
            </button>
          </div>
        </div>
      </div>

      <!-- Zero-Account Folder Sync (OneDrive / Dropbox / Drive Desktop / Local) -->
      <div class="space-y-3 rounded-xl border border-slate-200 p-4 dark:border-slate-800">
        <div class="flex flex-wrap items-center justify-between gap-2">
          <div class="flex items-center gap-2">
            <FolderOpen class="h-4 w-4 text-amber-500" />
            <h3 class="text-xs font-bold uppercase tracking-wider text-slate-800 dark:text-slate-100">
              Folder Sync (OneDrive / Dropbox / Drive Desktop)
            </h3>
          </div>
          <span
            class="rounded-full px-2.5 py-0.5 text-[10px] font-semibold {draft.localSyncFolder.trim()
              ? 'bg-emerald-500/15 text-emerald-600 dark:text-emerald-300'
              : 'bg-slate-200 text-slate-600 dark:bg-slate-800 dark:text-slate-400'}"
          >
            {draft.localSyncFolder.trim() ? "Active" : "Not Set"}
          </span>
        </div>

        <p class="text-[11px] text-slate-500 dark:text-slate-400">
          Pick any folder synced by OneDrive, Dropbox, Google Drive for Desktop, or a shared drive — zero logins or API keys required.
        </p>

        {#if folderErr}
          <div class="rounded-lg border border-red-500/40 bg-red-500/10 px-2.5 py-2 text-xs text-red-600 dark:text-red-300">
            {folderErr}
          </div>
        {/if}
        {#if folderMsg}
          <div class="rounded-lg border border-emerald-500/40 bg-emerald-500/10 px-2.5 py-2 text-xs text-emerald-700 dark:text-emerald-300">
            {folderMsg}
          </div>
        {/if}

        {#if draft.localSyncFolder.trim()}
          <div class="rounded-lg border border-slate-200 bg-slate-50 px-2.5 py-1.5 font-mono text-[11px] text-slate-700 dark:border-slate-700 dark:bg-slate-800/70 dark:text-slate-200">
            {draft.localSyncFolder}
          </div>
          <div class="flex flex-wrap items-center gap-2">
            <button
              type="button"
              disabled={folderBusy}
              onclick={() => void handleFolderSyncNow()}
              class="flex items-center gap-1.5 rounded-xl bg-amber-400 px-3 py-1.5 text-xs font-semibold text-slate-900 hover:bg-amber-300 disabled:opacity-50"
            >
              <RefreshCw class="h-3.5 w-3.5 {folderBusy ? 'animate-spin' : ''}" />
              <span>Sync Folder Now</span>
            </button>
            <button
              type="button"
              disabled={folderBusy}
              onclick={() => void handlePickSyncFolder()}
              class="rounded-xl border border-slate-300 px-3 py-1.5 text-xs font-medium text-slate-700 hover:bg-slate-100 dark:border-slate-700 dark:text-slate-200 dark:hover:bg-slate-800"
            >
              Change Folder
            </button>
            <button
              type="button"
              disabled={folderBusy}
              onclick={() => void handleClearSyncFolder()}
              class="rounded-xl border border-red-500/40 px-3 py-1.5 text-xs font-medium text-red-600 hover:bg-red-500/10 dark:text-red-300"
            >
              Disconnect
            </button>
          </div>

          <label class="flex cursor-pointer items-center justify-between rounded-xl border border-slate-200 px-3 py-2 dark:border-slate-800">
            <span class="text-xs font-medium text-slate-700 dark:text-slate-200">
              Auto-sync folder when opening StickyDock
            </span>
            <input
              type="checkbox"
              bind:checked={draft.autoSyncLocalFolder}
              class="h-4 w-4 accent-amber-400"
            />
          </label>
        {:else}
          <button
            type="button"
            disabled={folderBusy}
            onclick={() => void handlePickSyncFolder()}
            class="flex items-center gap-1.5 rounded-xl bg-amber-400 px-4 py-2 text-xs font-semibold text-slate-900 hover:bg-amber-300 disabled:opacity-50"
          >
            <FolderOpen class="h-4 w-4" />
            <span>{folderBusy ? "Opening Folder Picker..." : "Choose Sync Folder"}</span>
          </button>
        {/if}
      </div>

      <!-- Google Cloud Sync, Docs Mirror & Recovery -->
      <div class="space-y-3 rounded-xl border border-slate-200 p-4 dark:border-slate-800">
        <div class="flex flex-wrap items-center justify-between gap-2">
          <div class="flex items-center gap-2">
            <Cloud class="h-4 w-4 text-blue-500" />
            <h3 class="text-xs font-bold uppercase tracking-wider text-slate-800 dark:text-slate-100">
              Google Drive Sync, Docs & Recovery
            </h3>
          </div>
          <span
            class="rounded-full px-2.5 py-0.5 text-[10px] font-semibold {googleAuth.signedIn
              ? 'bg-blue-500/15 text-blue-600 dark:text-blue-300'
              : 'bg-slate-200 text-slate-600 dark:bg-slate-800 dark:text-slate-400'}"
          >
            {googleAuth.signedIn ? googleAuth.email ?? "Connected" : "Not Connected"}
          </span>
        </div>

        {#if googleErr}
          <div class="rounded-lg border border-red-500/40 bg-red-500/10 px-2.5 py-2 text-xs text-red-600 dark:text-red-300">
            {googleErr}
          </div>
        {/if}

        {#if googleMsg}
          <div class="rounded-lg border border-emerald-500/40 bg-emerald-500/10 px-2.5 py-2 text-xs text-emerald-700 dark:text-emerald-300">
            {googleMsg}
          </div>
        {/if}

        <div class="flex flex-wrap items-center justify-between gap-2">
          <div class="flex flex-wrap items-center gap-2">
            {#if !googleAuth.signedIn}
              <button
                type="button"
                disabled={googleBusy}
                onclick={() => {
                  if (
                    !googleAuth.ready &&
                    !draft.authBrokerUrl.trim() &&
                    !draft.googleClientId.trim()
                  ) {
                    showGoogleSetup = true;
                    googleErr =
                      "Google Auth Broker URL is not yet embedded in this build. Deploy /web to Vercel once (see Setup below) or paste your broker URL.";
                    return;
                  }
                  void handleGoogleSignIn();
                }}
                class="flex items-center gap-1.5 rounded-xl bg-blue-600 px-4 py-2 text-xs font-semibold text-white hover:bg-blue-500 disabled:opacity-50"
              >
                <Cloud class="h-4 w-4" />
                <span>{googleSigningIn ? "Waiting for Browser Login..." : "Sign in with Google"}</span>
              </button>
              {#if googleSigningIn}
                <button
                  type="button"
                  onclick={() => void handleGoogleSignIn()}
                  class="flex items-center gap-1 rounded-xl border border-blue-500/40 px-3 py-2 text-xs font-medium text-blue-600 hover:bg-blue-500/10 dark:text-blue-300"
                >
                  <RefreshCw class="h-3.5 w-3.5" />
                  <span>Retry</span>
                </button>
                <button
                  type="button"
                  onclick={handleCancelGoogleSignIn}
                  class="flex items-center gap-1 rounded-xl border border-slate-300 px-3 py-2 text-xs font-medium text-slate-700 hover:bg-slate-100 dark:border-slate-700 dark:text-slate-200 dark:hover:bg-slate-800"
                >
                  <X class="h-3.5 w-3.5" />
                  <span>Cancel</span>
                </button>
              {/if}
            {:else}
              <button
                type="button"
                disabled={googleBusy}
                onclick={() => void handleSyncFromSettings()}
                class="flex items-center gap-1.5 rounded-xl bg-blue-600 px-3 py-1.5 text-xs font-semibold text-white hover:bg-blue-500 disabled:opacity-50"
              >
                <RefreshCw class="h-3.5 w-3.5 {googleBusy ? 'animate-spin' : ''}" />
                <span>Sync Now</span>
              </button>

              <button
                type="button"
                disabled={googleBusy}
                onclick={() => void handleGoogleSignOut()}
                class="flex items-center gap-1.5 rounded-xl border border-slate-300 px-3 py-1.5 text-xs font-medium text-slate-700 hover:bg-slate-100 dark:border-slate-700 dark:text-slate-200 dark:hover:bg-slate-800"
              >
                <LogOut class="h-3.5 w-3.5" />
                <span>Sign Out</span>
              </button>
            {/if}
          </div>

          <button
            type="button"
            onclick={() => (showGoogleSetup = !showGoogleSetup)}
            class="text-[11px] font-medium text-slate-500 underline hover:text-slate-700 dark:text-slate-400 dark:hover:text-slate-200"
          >
            {showGoogleSetup ? "Hide Advanced Auth" : "Advanced / Self-Host Auth URL"}
          </button>
        </div>

        {#if showGoogleSetup}
          <div class="space-y-2.5 rounded-xl border border-slate-200 bg-slate-50 p-3 dark:border-slate-700 dark:bg-slate-800/60">
            <div class="flex flex-wrap items-center justify-between gap-2 text-[11px] font-semibold text-slate-700 dark:text-slate-200">
              <span>Vercel Auth Broker or Custom Google OAuth</span>
              <a
                href="https://console.cloud.google.com/apis/credentials"
                onclick={(e) => {
                  e.preventDefault();
                  void api.openExternalUrl("https://console.cloud.google.com/apis/credentials");
                }}
                class="inline-flex items-center gap-1 text-blue-600 hover:underline dark:text-blue-400"
              >
                <span>Open Google Console</span>
                <ExternalLink class="h-3 w-3" />
              </a>
            </div>
            <label class="flex flex-col gap-1 text-xs">
              <span class="font-medium text-slate-600 dark:text-slate-300">Vercel Auth Broker URL (Recommended — 1-click for all users)</span>
              <input
                type="url"
                bind:value={draft.authBrokerUrl}
                placeholder="https://stickydock.kedhrin.com"
                class="rounded-lg border border-slate-200 bg-white px-2.5 py-1.5 font-mono text-[11px] dark:border-slate-700 dark:bg-slate-900 dark:text-white"
              />
            </label>
            <div class="grid grid-cols-1 gap-2 sm:grid-cols-2">
              <label class="flex flex-col gap-1 text-xs">
                <span class="font-medium text-slate-600 dark:text-slate-300">Or Direct OAuth Client ID</span>
                <input
                  type="text"
                  bind:value={draft.googleClientId}
                  placeholder="xxxx.apps.googleusercontent.com"
                  class="rounded-lg border border-slate-200 bg-white px-2.5 py-1.5 font-mono text-[11px] dark:border-slate-700 dark:bg-slate-900 dark:text-white"
                />
              </label>
              <label class="flex flex-col gap-1 text-xs">
                <span class="font-medium text-slate-600 dark:text-slate-300">Client Secret (Optional)</span>
                <input
                  type="password"
                  bind:value={draft.googleClientSecret}
                  placeholder="Optional for Desktop PKCE"
                  class="rounded-lg border border-slate-200 bg-white px-2.5 py-1.5 font-mono text-[11px] dark:border-slate-700 dark:bg-slate-900 dark:text-white"
                />
              </label>
            </div>
          </div>
        {/if}

        {#if vaultStatus?.encrypted && googleAuth.signedIn}
          <div class="flex flex-wrap items-center justify-between gap-2 rounded-xl border border-slate-200 bg-slate-50 px-3 py-2 dark:border-slate-800 dark:bg-slate-800/50">
            <div>
              <div class="text-xs font-semibold text-slate-800 dark:text-slate-100">
                Google Account Password Recovery
              </div>
              <div class="text-[11px] text-slate-500">
                {vaultStatus.hasGoogleRecoverySlot
                  ? "Enabled — recovery key stored privately in Google Drive appDataFolder"
                  : "Opt-in backup so re-authenticating with Google can reset a forgotten Master Password"}
              </div>
            </div>

            {#if vaultStatus.hasGoogleRecoverySlot}
              <button
                type="button"
                disabled={googleBusy}
                onclick={() => void handleDisableGoogleRecovery()}
                class="rounded-lg border border-red-500/40 px-2.5 py-1 text-xs font-medium text-red-600 hover:bg-red-500/10 dark:text-red-300"
              >
                Remove Backup
              </button>
            {:else}
              <button
                type="button"
                disabled={googleBusy}
                onclick={() => void handleEnableGoogleRecovery()}
                class="rounded-lg bg-amber-400 px-3 py-1 text-xs font-semibold text-slate-900 hover:bg-amber-300 disabled:opacity-50"
              >
                Enable Recovery
              </button>
            {/if}
          </div>
        {/if}
      </div>

      <!-- App Updates -->
      <div class="space-y-3 border-b border-slate-200 pb-5 dark:border-slate-800">
        <div class="flex items-center justify-between gap-2">
          <div class="flex items-center gap-1.5 text-xs font-bold uppercase tracking-wider text-slate-500 dark:text-slate-400">
            <ArrowDownToLine class="h-3.5 w-3.5" />
            <span>App Updates</span>
          </div>
          <span class="rounded-full bg-slate-100 px-2.5 py-0.5 font-mono text-[11px] font-semibold text-slate-700 dark:bg-slate-800 dark:text-slate-200">
            v{appVersion}
          </span>
        </div>

        <div class="flex flex-wrap items-center gap-2">
          <button
            type="button"
            disabled={updateChecking || updateInstalling}
            onclick={() => void handleCheckUpdates()}
            class="inline-flex items-center gap-1.5 rounded-xl border border-slate-200 bg-white px-3 py-1.5 text-xs font-semibold text-slate-800 hover:bg-slate-50 disabled:opacity-50 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-100 dark:hover:bg-slate-700"
          >
            <RefreshCw class="h-3.5 w-3.5 {updateChecking ? 'animate-spin' : ''}" />
            <span>{updateChecking ? "Checking..." : "Check for Updates"}</span>
          </button>

          {#if updateResult?.available}
            <button
              type="button"
              disabled={updateInstalling}
              onclick={() => void handleInstallUpdate()}
              class="inline-flex items-center gap-1.5 rounded-xl bg-emerald-600 px-3 py-1.5 text-xs font-semibold text-white hover:bg-emerald-500 disabled:opacity-50"
            >
              <ArrowDownToLine class="h-3.5 w-3.5" />
              <span>
                {#if updateInstalling}
                  Downloading{updateProgress !== null ? ` ${updateProgress}%` : "..."}
                {:else}
                  Download & Install v{updateResult.version}
                {/if}
              </span>
            </button>
          {/if}
        </div>

        {#if updateInstalling && updateProgress !== null}
          <div class="h-1.5 w-full overflow-hidden rounded-full bg-slate-200 dark:bg-slate-800">
            <div
              class="h-full bg-emerald-500 transition-all"
              style="width: {updateProgress}%"
            ></div>
          </div>
        {/if}

        {#if updateResult?.available && updateResult.notes}
          <div class="rounded-xl border border-emerald-200 bg-emerald-50/70 p-2.5 text-[11px] whitespace-pre-wrap text-emerald-900 dark:border-emerald-900/50 dark:bg-emerald-950/30 dark:text-emerald-200">
            {updateResult.notes}
          </div>
        {/if}

        {#if updateMsg}
          <p class="text-[11px] font-medium text-emerald-600 dark:text-emerald-400">
            {updateMsg}
          </p>
        {/if}
        {#if updateErr}
          <p class="text-[11px] font-medium text-red-600 dark:text-red-400">
            {updateErr}
          </p>
        {/if}

        {#if updaterAuth.hasSavedToken || updaterAuth.hasGhCliToken}
          <div class="pt-1">
            {#if updaterAuth.hasGhCliToken && !updaterAuth.hasSavedToken}
              <p class="mb-1 text-[11px] text-emerald-600 dark:text-emerald-400">
                GitHub CLI (<code>gh</code>) login detected.
              </p>
            {/if}
            <button
              type="button"
              onclick={() => (showPrivateTokenBox = !showPrivateTokenBox)}
              class="text-[11px] font-medium text-slate-500 underline hover:text-slate-700 dark:text-slate-400 dark:hover:text-slate-200"
            >
              {showPrivateTokenBox ? "Hide" : "Manage"} optional GitHub updater token
            </button>

            {#if showPrivateTokenBox}
              <div class="mt-2 space-y-2 rounded-xl border border-slate-200 bg-slate-50 p-3 dark:border-slate-700 dark:bg-slate-800/60">
                <div class="flex gap-2">
                  <input
                    type="password"
                    placeholder={updaterAuth.hasSavedToken ? "Token saved (paste new token to replace)" : "ghp_... or github_pat_..."}
                    bind:value={privateTokenInput}
                    class="flex-1 rounded-lg border border-slate-200 bg-white px-2.5 py-1.5 font-mono text-xs dark:border-slate-700 dark:bg-slate-900 dark:text-slate-100"
                  />
                  <button
                    type="button"
                    disabled={!privateTokenInput.trim()}
                    onclick={() => void handleSavePrivateToken()}
                    class="rounded-lg bg-amber-400 px-3 py-1.5 text-xs font-semibold text-slate-900 hover:bg-amber-300 disabled:opacity-50"
                  >
                    Save
                  </button>
                  {#if updaterAuth.hasSavedToken}
                    <button
                      type="button"
                      onclick={() => void handleClearPrivateToken()}
                      class="rounded-lg border border-red-500/40 px-2.5 py-1.5 text-xs font-medium text-red-600 hover:bg-red-500/10 dark:text-red-300"
                    >
                      Clear
                    </button>
                  {/if}
                </div>
              </div>
            {/if}
          </div>
        {/if}
      </div>

      <!-- Global Hotkeys -->
      <div class="space-y-2.5">
        <div class="flex items-center gap-1.5 text-xs font-bold uppercase tracking-wider text-slate-500 dark:text-slate-400">
          <Keyboard class="h-3.5 w-3.5" />
          <span>Global Hotkeys</span>
        </div>

        <div class="grid grid-cols-1 gap-2 sm:grid-cols-2">
          <label class="flex flex-col gap-1 text-xs">
            <span class="font-medium text-slate-600 dark:text-slate-300">New Sticky Note</span>
            <input
              type="text"
              bind:value={draft.hotkeys.newNote}
              class="rounded-lg border border-slate-200 bg-slate-50 px-2.5 py-1.5 font-mono text-xs dark:border-slate-700 dark:bg-slate-800 dark:text-slate-100"
            />
          </label>
          <label class="flex flex-col gap-1 text-xs">
            <span class="font-medium text-slate-600 dark:text-slate-300">Toggle Dock Mode</span>
            <input
              type="text"
              bind:value={draft.hotkeys.toggleDock}
              class="rounded-lg border border-slate-200 bg-slate-50 px-2.5 py-1.5 font-mono text-xs dark:border-slate-700 dark:bg-slate-800 dark:text-slate-100"
            />
          </label>
          <label class="flex flex-col gap-1 text-xs">
            <span class="font-medium text-slate-600 dark:text-slate-300">Super Lightweight Mode</span>
            <input
              type="text"
              bind:value={draft.hotkeys.toggleLightweight}
              class="rounded-lg border border-slate-200 bg-slate-50 px-2.5 py-1.5 font-mono text-xs dark:border-slate-700 dark:bg-slate-800 dark:text-slate-100"
            />
          </label>
          <label class="flex flex-col gap-1 text-xs">
            <span class="font-medium text-slate-600 dark:text-slate-300">Show / Hide All Notes</span>
            <input
              type="text"
              bind:value={draft.hotkeys.toggleAllNotes}
              class="rounded-lg border border-slate-200 bg-slate-50 px-2.5 py-1.5 font-mono text-xs dark:border-slate-700 dark:bg-slate-800 dark:text-slate-100"
            />
          </label>
          <label class="flex flex-col gap-1 text-xs sm:col-span-2">
            <span class="font-medium text-slate-600 dark:text-slate-300">Lock Vault</span>
            <input
              type="text"
              bind:value={draft.hotkeys.lockVault}
              class="rounded-lg border border-slate-200 bg-slate-50 px-2.5 py-1.5 font-mono text-xs dark:border-slate-700 dark:bg-slate-800 dark:text-slate-100"
            />
          </label>
        </div>
      </div>
    </div>

    <div
      class="flex items-center justify-end gap-2 border-t border-slate-200 px-5 py-3 dark:border-slate-800"
    >
      <button
        type="button"
        disabled={Boolean(revealedRecoveryPhrase && !phraseConfirmed)}
        onclick={onClose}
        class="rounded-xl px-4 py-1.5 text-sm font-medium text-slate-600 hover:bg-slate-100 disabled:opacity-40 dark:text-slate-300 dark:hover:bg-slate-800"
      >
        Cancel
      </button>
      <button
        type="button"
        disabled={saving || Boolean(revealedRecoveryPhrase && !phraseConfirmed)}
        onclick={handleSave}
        class="rounded-xl bg-amber-400 px-4 py-1.5 text-sm font-semibold text-slate-900 hover:bg-amber-300 disabled:opacity-50"
      >
        {saving ? "Saving..." : "Save Settings"}
      </button>
    </div>
  </div>
</div>
