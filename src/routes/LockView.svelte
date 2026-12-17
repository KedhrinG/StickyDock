<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import {
    AlertCircle,
    ArrowLeft,
    Cloud,
    Fingerprint,
    KeyRound,
    Lock,
    RefreshCw,
    ShieldCheck,
    X,
  } from "lucide-svelte";
  import { api } from "../lib/api/tauri";
  import { vaultStore } from "../lib/stores/vault.svelte";

  interface Props {
    onUnlocked: () => void;
  }

  let { onUnlocked }: Props = $props();

  let mode = $state<"unlock" | "recovery" | "google_recovery">("unlock");
  let password = $state("");
  let recoveryPhrase = $state("");
  let newPassword = $state("");
  let confirmPassword = $state("");
  let googleClientId = $state("");
  let busy = $state(false);
  let errorMsg = $state<string | null>(null);
  let googleRecoverySeq = 0;

  const status = $derived(vaultStore.status);
  const isEncrypted = $derived(Boolean(status?.encrypted));
  const hasPasskey = $derived(Boolean(status?.hasPasskeySlot));
  const hasGoogleRecovery = $derived(Boolean(status?.hasGoogleRecoverySlot));
  const passkeyLabel = $derived(
    status?.passkeyKind === "webauthn_prf"
      ? "Unlock with Passkey (WebAuthn PRF)"
      : "Unlock with Windows Hello",
  );

  onMount(() => {
    void vaultStore.refresh();
  });

  onDestroy(() => {
    if (mode === "google_recovery" && busy) {
      void api.cancelGoogleSignIn();
    }
  });

  function formatError(err: unknown): string {
    if (typeof err === "object" && err !== null && "message" in err) {
      return String((err as { message: unknown }).message);
    }
    return String(err);
  }

  async function handlePasswordUnlock() {
    errorMsg = null;
    if (!isEncrypted) {
      onUnlocked();
      return;
    }
    const pw = password;
    password = "";
    busy = true;
    try {
      await api.unlockVaultPassword(pw);
      onUnlocked();
    } catch (err) {
      errorMsg = formatError(err);
    } finally {
      busy = false;
    }
  }

  async function handlePasskeyUnlock() {
    errorMsg = null;
    busy = true;
    try {
      await api.unlockVaultPasskey();
      onUnlocked();
    } catch (err) {
      errorMsg = formatError(err);
    } finally {
      busy = false;
    }
  }

  async function handleRecoveryUnlock() {
    errorMsg = null;
    if (newPassword.length < 8) {
      errorMsg = "New master password must be at least 8 characters.";
      return;
    }
    if (newPassword !== confirmPassword) {
      errorMsg = "New master passwords do not match.";
      return;
    }
    const phrase = recoveryPhrase;
    const nextPw = newPassword;
    recoveryPhrase = "";
    newPassword = "";
    confirmPassword = "";
    busy = true;
    try {
      await api.unlockVaultRecoveryPhrase(phrase, nextPw);
      onUnlocked();
    } catch (err) {
      errorMsg = formatError(err);
    } finally {
      busy = false;
    }
  }

  async function handleGoogleRecoveryUnlock() {
    errorMsg = null;
    if (newPassword.length < 8) {
      errorMsg = "New master password must be at least 8 characters.";
      return;
    }
    if (newPassword !== confirmPassword) {
      errorMsg = "New master passwords do not match.";
      return;
    }
    const seq = ++googleRecoverySeq;
    const nextPw = newPassword;
    busy = true;
    try {
      await api.recoverVaultViaGoogle(nextPw, googleClientId || null, null);
      if (seq !== googleRecoverySeq) return;
      newPassword = "";
      confirmPassword = "";
      onUnlocked();
    } catch (err) {
      if (seq === googleRecoverySeq) {
        errorMsg = formatError(err);
      }
    } finally {
      if (seq === googleRecoverySeq) {
        busy = false;
      }
    }
  }

  function handleCancelGoogleRecovery() {
    googleRecoverySeq += 1;
    busy = false;
    errorMsg = "Google sign-in cancelled.";
    void api.cancelGoogleSignIn();
  }
</script>

<div class="flex h-full w-full items-center justify-center bg-slate-950 p-6 text-slate-100">
  <div class="w-full max-w-md rounded-2xl border border-slate-800 bg-slate-900 p-6 shadow-2xl">
    <div class="mb-5 flex flex-col items-center text-center">
      <div
        class="mb-3 flex h-12 w-12 items-center justify-center rounded-2xl bg-amber-400/15 text-amber-400 ring-1 ring-amber-400/30"
      >
        <Lock class="h-6 w-6" />
      </div>
      <h1 class="text-lg font-bold tracking-tight">
        {isEncrypted ? "StickyDock Vault Locked" : "StickyDock Privacy Screen"}
      </h1>
      <p class="mt-1 text-xs text-slate-400">
        {isEncrypted
          ? "SQLCipher handle closed and keys wiped from memory."
          : "All floating sticky notes are hidden. Vault encryption is currently off."}
      </p>
    </div>

    {#if errorMsg}
      <div
        class="mb-4 flex items-start gap-2 rounded-xl border border-red-500/40 bg-red-950/50 px-3 py-2.5 text-xs text-red-200"
      >
        <AlertCircle class="mt-0.5 h-4 w-4 shrink-0 text-red-400" />
        <span>{errorMsg}</span>
      </div>
    {/if}

    {#if mode === "unlock"}
      {#if isEncrypted}
        <form
          onsubmit={(e) => {
            e.preventDefault();
            void handlePasswordUnlock();
          }}
          class="space-y-3"
        >
          <div>
            <label class="mb-1 block text-xs font-medium text-slate-300" for="master-pw">
              Master Password
            </label>
            <div class="relative">
              <KeyRound
                class="pointer-events-none absolute left-3 top-1/2 h-4 w-4 -translate-y-1/2 text-slate-500"
              />
              <input
                id="master-pw"
                type="password"
                bind:value={password}
                disabled={busy}
                autocomplete="current-password"
                placeholder="Enter master password..."
                class="w-full rounded-xl border border-slate-700 bg-slate-800 py-2 pl-9 pr-3 text-sm text-white outline-none focus:border-amber-400 focus:ring-2 focus:ring-amber-400/30 disabled:opacity-60"
              />
            </div>
          </div>

          <button
            type="submit"
            disabled={busy || !password}
            class="flex w-full items-center justify-center gap-2 rounded-xl bg-amber-400 py-2 text-sm font-semibold text-slate-900 transition hover:bg-amber-300 disabled:opacity-50"
          >
            <ShieldCheck class="h-4 w-4" />
            <span>{busy ? "Decrypting Vault..." : "Unlock Vault"}</span>
          </button>
        </form>

        <div class="mt-4 space-y-2.5 border-t border-slate-800 pt-4">
          {#if hasPasskey}
            <button
              type="button"
              disabled={busy}
              onclick={() => void handlePasskeyUnlock()}
              class="flex w-full items-center justify-center gap-2 rounded-xl border border-amber-400/40 bg-amber-400/10 py-2 text-xs font-semibold text-amber-300 transition hover:bg-amber-400/20 disabled:opacity-50"
            >
              <Fingerprint class="h-4 w-4 text-amber-400" />
              <span>{passkeyLabel}</span>
            </button>
          {/if}

          <div class="flex flex-wrap items-center justify-between gap-2 pt-1 text-[11px]">
            <button
              type="button"
              onclick={() => {
                errorMsg = null;
                mode = "recovery";
              }}
              class="text-amber-400 hover:underline"
            >
              Use 24-word Phrase
            </button>

            {#if hasGoogleRecovery}
              <button
                type="button"
                onclick={() => {
                  errorMsg = null;
                  mode = "google_recovery";
                }}
                class="text-blue-400 hover:underline"
              >
                Forgot Password? Recover via Google
              </button>
            {/if}
          </div>
        </div>

        <div class="mt-4 flex items-start gap-2 rounded-xl border border-amber-500/30 bg-amber-500/10 px-3 py-2 text-[11px] leading-relaxed text-amber-200/90">
          <AlertCircle class="mt-0.5 h-3.5 w-3.5 shrink-0 text-amber-400" />
          <span>
            <strong class="text-amber-200">Local-only encryption:</strong> Protects local files on this PC only. Cloud/folder-synced copies are not encrypted, and encryption keys stay local so vault encryption won't work across multiple machines.
          </span>
        </div>
      {:else}
        <button
          type="button"
          onclick={onUnlocked}
          class="flex w-full items-center justify-center gap-2 rounded-xl bg-amber-400 py-2 text-sm font-semibold text-slate-900 transition hover:bg-amber-300"
        >
          <ShieldCheck class="h-4 w-4" />
          <span>Resume StickyDock</span>
        </button>
        <p class="mt-3 text-center text-[11px] text-slate-500">
          Enable AES-256 SQLCipher Vault Encryption in Settings to require a Master Password or Windows Hello.
        </p>
      {/if}
    {:else if mode === "recovery"}
      <form
        onsubmit={(e) => {
          e.preventDefault();
          void handleRecoveryUnlock();
        }}
        class="space-y-3"
      >
        <div>
          <label class="mb-1 block text-xs font-medium text-slate-300" for="rec-phrase">
            24-Word Recovery Phrase
          </label>
          <textarea
            id="rec-phrase"
            rows="3"
            bind:value={recoveryPhrase}
            disabled={busy}
            placeholder="Enter all 24 recovery words separated by spaces..."
            class="w-full rounded-xl border border-slate-700 bg-slate-800 p-2.5 font-mono text-xs text-white outline-none focus:border-amber-400 focus:ring-2 focus:ring-amber-400/30"
          ></textarea>
        </div>

        <div class="grid grid-cols-1 gap-2 sm:grid-cols-2">
          <input
            type="password"
            bind:value={newPassword}
            disabled={busy}
            placeholder="New password (8+ chars)"
            class="rounded-xl border border-slate-700 bg-slate-800 px-3 py-2 text-xs text-white outline-none focus:border-amber-400"
          />
          <input
            type="password"
            bind:value={confirmPassword}
            disabled={busy}
            placeholder="Confirm new password"
            class="rounded-xl border border-slate-700 bg-slate-800 px-3 py-2 text-xs text-white outline-none focus:border-amber-400"
          />
        </div>

        <button
          type="submit"
          disabled={busy || !recoveryPhrase.trim()}
          class="flex w-full items-center justify-center gap-2 rounded-xl bg-amber-400 py-2 text-sm font-semibold text-slate-900 transition hover:bg-amber-300 disabled:opacity-50"
        >
          <RefreshCw class="h-4 w-4" />
          <span>{busy ? "Recovering..." : "Recover & Set New Password"}</span>
        </button>

        <button
          type="button"
          onclick={() => {
            errorMsg = null;
            mode = "unlock";
          }}
          class="flex w-full items-center justify-center gap-1.5 pt-1 text-xs text-slate-400 hover:text-slate-200"
        >
          <ArrowLeft class="h-3.5 w-3.5" />
          <span>Back to Password Unlock</span>
        </button>
      </form>
    {:else}
      <form
        onsubmit={(e) => {
          e.preventDefault();
          void handleGoogleRecoveryUnlock();
        }}
        class="space-y-3"
      >
        <p class="text-xs text-slate-300">
          Re-authenticate with your linked Google Account to retrieve your encrypted recovery key from Google Drive's private <code>appDataFolder</code> and set a new Master Password.
        </p>

        <div class="grid grid-cols-1 gap-2 sm:grid-cols-2">
          <input
            type="password"
            bind:value={newPassword}
            disabled={busy}
            placeholder="New password (8+ chars)"
            class="rounded-xl border border-slate-700 bg-slate-800 px-3 py-2 text-xs text-white outline-none focus:border-amber-400"
          />
          <input
            type="password"
            bind:value={confirmPassword}
            disabled={busy}
            placeholder="Confirm new password"
            class="rounded-xl border border-slate-700 bg-slate-800 px-3 py-2 text-xs text-white outline-none focus:border-amber-400"
          />
        </div>

        <input
          type="text"
          bind:value={googleClientId}
          disabled={busy}
          placeholder="OAuth Client ID (optional if saved)"
          class="w-full rounded-xl border border-slate-700 bg-slate-800 px-3 py-2 font-mono text-[11px] text-white outline-none focus:border-blue-400"
        />

        <button
          type="submit"
          disabled={busy || !newPassword}
          class="flex w-full items-center justify-center gap-2 rounded-xl bg-blue-600 py-2 text-sm font-semibold text-white transition hover:bg-blue-500 disabled:opacity-50"
        >
          <Cloud class="h-4 w-4" />
          <span>{busy ? "Waiting for Google Sign-In..." : "Sign in with Google & Recover"}</span>
        </button>

        {#if busy}
          <div class="grid grid-cols-2 gap-2">
            <button
              type="button"
              onclick={() => void handleGoogleRecoveryUnlock()}
              class="flex items-center justify-center gap-1.5 rounded-xl border border-blue-500/40 py-1.5 text-xs font-medium text-blue-300 hover:bg-blue-500/10"
            >
              <RefreshCw class="h-3.5 w-3.5" />
              <span>Retry</span>
            </button>
            <button
              type="button"
              onclick={handleCancelGoogleRecovery}
              class="flex items-center justify-center gap-1.5 rounded-xl border border-slate-700 py-1.5 text-xs font-medium text-slate-300 hover:bg-slate-800"
            >
              <X class="h-3.5 w-3.5" />
              <span>Cancel</span>
            </button>
          </div>
        {/if}

        <button
          type="button"
          onclick={() => {
            if (busy) handleCancelGoogleRecovery();
            errorMsg = null;
            mode = "unlock";
          }}
          class="flex w-full items-center justify-center gap-1.5 pt-1 text-xs text-slate-400 hover:text-slate-200"
        >
          <ArrowLeft class="h-3.5 w-3.5" />
          <span>Back to Password Unlock</span>
        </button>
      </form>
    {/if}
  </div>
</div>
