import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  ActiveProgramInfo,
  AppSettings,
  ConflictResolution,
  CreateNoteInput,
  CustomTexture,
  DistinctFilters,
  EnableVaultResult,
  GoogleAuthStatus,
  LocalWindowState,
  MediaAsset,
  MirrorDocResult,
  MirrorMode,
  Note,
  NoteSearchFilter,
  NotesChangedEvent,
  NoteWithWindowState,
  SaveThemePresetInput,
  ShareDocResult,
  ShareRole,
  SyncReport,
  SystemStatus,
  ThemePreset,
  UpdateCheckResult,
  UpdateNoteInput,
  UpdateProgressEvent,
  UpdaterAuthInfo,
  VaultStatus,
  ZLayer,
} from "./types";

export const api = {
  listNotes: (filter?: NoteSearchFilter) =>
    invoke<NoteWithWindowState[]>("list_notes", { filter: filter ?? null }),

  getNote: (noteId: string) => invoke<Note>("get_note", { noteId }),

  createNote: (input?: CreateNoteInput, openWindow = true) =>
    invoke<Note>("create_note", { input: input ?? null, openWindow }),

  updateNote: (noteId: string, patch: UpdateNoteInput) =>
    invoke<Note>("update_note", { noteId, patch }),

  deleteNote: (noteId: string) => invoke<void>("delete_note", { noteId }),

  restoreNote: (noteId: string) => invoke<Note>("restore_note", { noteId }),

  duplicateNote: (noteId: string, openWindow = true) =>
    invoke<Note>("duplicate_note", { noteId, openWindow }),

  listDistinctFilters: () => invoke<DistinctFilters>("list_distinct_filters"),

  flattenNoteToPlainText: (noteId: string) =>
    invoke<Note>("flatten_note_to_plain_text", { noteId }),

  listSystemFonts: () => invoke<string[]>("list_system_fonts"),

  storeMediaAsset: (params: {
    noteId?: string | null;
    dataBase64: string;
    ext: string;
    mimeType: string;
    width?: number | null;
    height?: number | null;
    posterSha256?: string | null;
  }) =>
    invoke<MediaAsset>("store_media_asset", {
      noteId: params.noteId ?? null,
      dataBase64: params.dataBase64,
      ext: params.ext,
      mimeType: params.mimeType,
      width: params.width ?? null,
      height: params.height ?? null,
      posterSha256: params.posterSha256 ?? null,
    }),

  syncNoteMedia: (noteId: string, hashes: string[]) =>
    invoke<void>("sync_note_media", { noteId, hashes }),

  openNoteWindow: (noteId: string) =>
    invoke<LocalWindowState>("open_note_window", { noteId }),

  closeNoteWindow: (noteId: string) =>
    invoke<void>("close_note_window", { noteId }),

  toggleRollUp: (noteId: string) =>
    invoke<LocalWindowState>("toggle_roll_up", { noteId }),

  setNoteZLayer: (noteId: string, layer: ZLayer) =>
    invoke<LocalWindowState>("set_note_z_layer", { noteId, layer }),

  getNoteWindowState: (noteId: string) =>
    invoke<LocalWindowState | null>("get_note_window_state", { noteId }),

  snapNoteWindow: (noteId: string) =>
    invoke<LocalWindowState>("snap_note_window", { noteId }),

  toggleDock: () => invoke<void>("toggle_dock"),

  openDockWindow: () => invoke<void>("open_dock_window"),

  toggleTrayPopup: () => invoke<void>("toggle_tray_popup"),

  toggleAllNotes: () => invoke<boolean>("toggle_all_notes"),

  lockVaultNow: () => invoke<void>("lock_vault_now"),

  resetNotePosition: (noteId: string) =>
    invoke<LocalWindowState>("reset_note_position", { noteId }),

  resetAllNotePositions: () => invoke<number>("reset_all_note_positions"),

  getSettings: () => invoke<AppSettings>("get_settings"),

  saveSettings: (settings: AppSettings) =>
    invoke<AppSettings>("save_settings", { settings }),

  setAutoLockMinutes: (minutes: number) =>
    invoke<AppSettings>("set_auto_lock_minutes", { minutes }),

  getLaunchOnStartup: () => invoke<boolean>("get_launch_on_startup"),

  setLaunchOnStartup: (enabled: boolean) =>
    invoke<boolean>("set_launch_on_startup", { enabled }),

  openExternalUrl: (url: string) => invoke<void>("open_external_url", { url }),

  listThemePresets: () => invoke<ThemePreset[]>("list_theme_presets"),

  saveThemePreset: (input: SaveThemePresetInput) =>
    invoke<ThemePreset>("save_theme_preset", { input }),

  deleteThemePreset: (presetId: string) =>
    invoke<void>("delete_theme_preset", { presetId }),

  exportThemePack: (includeBuiltin = false) =>
    invoke<string>("export_theme_pack", { includeBuiltin }),

  importThemePack: (packJson: string) =>
    invoke<ThemePreset[]>("import_theme_pack", { packJson }),

  listCustomTextures: () => invoke<CustomTexture[]>("list_custom_textures"),

  importCustomTexture: (params: {
    name: string;
    dataBase64: string;
    ext: string;
    mimeType: string;
  }) => invoke<CustomTexture>("import_custom_texture", params),

  deleteCustomTexture: (textureId: string) =>
    invoke<void>("delete_custom_texture", { textureId }),

  getSystemStatus: () => invoke<SystemStatus>("get_system_status"),

  getLastActiveProgram: () =>
    invoke<ActiveProgramInfo | null>("get_last_active_program"),

  getVaultStatus: () => invoke<VaultStatus>("get_vault_status"),

  enableVaultEncryption: (password: string) =>
    invoke<EnableVaultResult>("enable_vault_encryption", { password }),

  unlockVaultPassword: (password: string) =>
    invoke<VaultStatus>("unlock_vault_password", { password }),

  unlockVaultPasskey: () => invoke<VaultStatus>("unlock_vault_passkey"),

  unlockVaultRecoveryPhrase: (phrase: string, newPassword: string) =>
    invoke<VaultStatus>("unlock_vault_recovery_phrase", { phrase, newPassword }),

  changeMasterPassword: (currentPassword: string, newPassword: string) =>
    invoke<VaultStatus>("change_master_password", {
      currentPassword,
      newPassword,
    }),

  enrollPasskey: () => invoke<VaultStatus>("enroll_passkey"),

  removePasskey: () => invoke<VaultStatus>("remove_passkey"),

  disableVaultEncryption: (password: string) =>
    invoke<VaultStatus>("disable_vault_encryption", { password }),

  getGoogleAuthStatus: () => invoke<GoogleAuthStatus>("get_google_auth_status"),

  googleSignIn: (clientId?: string | null, clientSecret?: string | null) =>
    invoke<GoogleAuthStatus>("google_sign_in", {
      clientId: clientId ?? null,
      clientSecret: clientSecret ?? null,
    }),

  cancelGoogleSignIn: () => invoke<void>("cancel_google_sign_in"),

  googleSignOut: () => invoke<GoogleAuthStatus>("google_sign_out"),

  syncNow: () => invoke<SyncReport>("sync_now"),

  pickLocalSyncFolder: () => invoke<string | null>("pick_local_sync_folder"),

  clearLocalSyncFolder: () => invoke<AppSettings>("clear_local_sync_folder"),

  syncLocalFolderNow: () => invoke<SyncReport>("sync_local_folder_now"),

  setNoteEditingState: (noteId: string, editing: boolean) =>
    invoke<void>("set_note_editing_state", { noteId, editing }),

  resolveNoteConflict: (noteId: string, resolution: ConflictResolution) =>
    invoke<Note>("resolve_note_conflict", { noteId, resolution }),

  enableGoogleRecovery: () => invoke<VaultStatus>("enable_google_recovery"),

  disableGoogleRecovery: () => invoke<VaultStatus>("disable_google_recovery"),

  recoverVaultViaGoogle: (
    newPassword: string,
    clientId?: string | null,
    clientSecret?: string | null,
  ) =>
    invoke<VaultStatus>("recover_vault_via_google", {
      newPassword,
      clientId: clientId ?? null,
      clientSecret: clientSecret ?? null,
    }),

  mirrorNoteToGoogleDoc: (noteId: string, mode?: MirrorMode) =>
    invoke<MirrorDocResult>("mirror_note_to_google_doc", {
      noteId,
      mode: mode ?? "auto",
    }),

  setDocSharePermission: (noteId: string, role: ShareRole) =>
    invoke<ShareDocResult>("set_doc_share_permission", { noteId, role }),

  onNotesChanged: (cb: (event: NotesChangedEvent) => void): Promise<UnlistenFn> =>
    listen<NotesChangedEvent>("notes:changed", (e) => cb(e.payload)),

  onWindowStateChanged: (cb: (state: LocalWindowState) => void): Promise<UnlistenFn> =>
    listen<LocalWindowState>("note:window_state", (e) => cb(e.payload)),

  onSettingsChanged: (cb: (settings: AppSettings) => void): Promise<UnlistenFn> =>
    listen<AppSettings>("settings:changed", (e) => cb(e.payload)),

  onVaultLocked: (cb: () => void): Promise<UnlistenFn> =>
    listen("vault:locked", () => cb()),

  onVaultUnlocked: (cb: () => void): Promise<UnlistenFn> =>
    listen("vault:unlocked", () => cb()),

  onVaultStatusChanged: (cb: (status: VaultStatus) => void): Promise<UnlistenFn> =>
    listen<VaultStatus>("vault:status_changed", (e) => cb(e.payload)),

  onPresetsChanged: (cb: () => void): Promise<UnlistenFn> =>
    listen("presets:changed", () => cb()),

  onTexturesChanged: (cb: () => void): Promise<UnlistenFn> =>
    listen("textures:changed", () => cb()),

  onForegroundChanged: (cb: (info: ActiveProgramInfo) => void): Promise<UnlistenFn> =>
    listen<ActiveProgramInfo>("tracker:foreground_changed", (e) => cb(e.payload)),

  onGoogleAuthChanged: (cb: (status: GoogleAuthStatus) => void): Promise<UnlistenFn> =>
    listen<GoogleAuthStatus>("google_auth:changed", (e) => cb(e.payload)),

  onSyncCompleted: (cb: (report: SyncReport) => void): Promise<UnlistenFn> =>
    listen<SyncReport>("sync:completed", (e) => cb(e.payload)),

  onSyncStatus: (cb: (syncing: boolean) => void): Promise<UnlistenFn> =>
    listen<boolean>("sync:status", (e) => cb(e.payload)),

  getAppVersion: () => invoke<string>("get_app_version"),

  checkForUpdate: () => invoke<UpdateCheckResult>("check_for_update"),

  downloadAndInstallUpdate: () => invoke<void>("download_and_install_update"),

  getUpdaterTokenStatus: () => invoke<UpdaterAuthInfo>("get_updater_token_status"),

  setUpdaterToken: (token: string) => invoke<boolean>("set_updater_token", { token }),

  clearUpdaterToken: () => invoke<boolean>("clear_updater_token"),

  onUpdaterProgress: (cb: (ev: UpdateProgressEvent) => void): Promise<UnlistenFn> =>
    listen<UpdateProgressEvent>("updater:progress", (e) => cb(e.payload)),
};
