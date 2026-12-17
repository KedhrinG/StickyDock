export type ZLayer = "top" | "normal" | "desktop";

export interface Note {
  id: string;
  title: string;
  contentJson: string;
  contentMarkdown: string;
  plainText: string;
  isLightweight: boolean;
  colorHex: string;
  textureId: string;
  fontFamily: string;
  fontSize: number;
  opacity: number;
  themePresetId: string | null;
  isPinned: boolean;
  isArchived: boolean;
  tags: string[];
  appExe: string | null;
  appFriendlyName: string | null;
  appWindowTitle: string | null;
  autoSurface: boolean;
  baseHash: string | null;
  localHash: string;
  driveFileId: string | null;
  lastSyncedRevisionId: string | null;
  remotePendingJson: string | null;
  hasConflict: boolean;
  linkedDocId: string | null;
  linkedDocRevisionId: string | null;
  linkedDocUrl: string | null;
  createdAt: number;
  updatedAt: number;
  deletedAt: number | null;
}

export interface LocalWindowState {
  noteId: string;
  isOpen: boolean;
  x: number;
  y: number;
  width: number;
  height: number;
  expandedHeight: number;
  monitorId: string | null;
  zLayer: ZLayer;
  isRolledUp: boolean;
  updatedAt: number;
}

export interface NoteWithWindowState extends Note {
  windowState: LocalWindowState | null;
}

export interface CreateNoteInput {
  title?: string;
  contentJson?: string;
  contentMarkdown?: string;
  plainText?: string;
  isLightweight?: boolean;
  colorHex?: string;
  textureId?: string;
  fontFamily?: string;
  fontSize?: number;
  opacity?: number;
  themePresetId?: string | null;
  tags?: string[];
  isPinned?: boolean;
  appExe?: string | null;
  appFriendlyName?: string | null;
  appWindowTitle?: string | null;
  autoSurface?: boolean;
}

export interface UpdateNoteInput {
  title?: string;
  contentJson?: string;
  contentMarkdown?: string;
  plainText?: string;
  isLightweight?: boolean;
  colorHex?: string;
  textureId?: string;
  fontFamily?: string;
  fontSize?: number;
  opacity?: number;
  themePresetId?: string | null;
  isPinned?: boolean;
  isArchived?: boolean;
  tags?: string[];
  appExe?: string | null;
  appFriendlyName?: string | null;
  autoSurface?: boolean;
  preserveRich?: boolean;
}

export interface NoteSearchFilter {
  query?: string;
  pinnedOnly?: boolean;
  colorHex?: string | null;
  appExe?: string | null;
  tag?: string | null;
  mirroredOnly?: boolean;
  includeArchived?: boolean;
}

export interface ProgramFilterOption {
  exe: string;
  friendlyName: string;
}

export interface DistinctFilters {
  colors: string[];
  tags: string[];
  programs: ProgramFilterOption[];
}

export interface ThemePreset {
  id: string;
  name: string;
  colorHex: string;
  textureId: string;
  fontFamily: string;
  fontSize: number;
  opacity: number;
  defaultLightweight: boolean;
  isBuiltin: boolean;
  sortOrder: number;
  updatedAt: number;
}

export interface SaveThemePresetInput {
  id?: string | null;
  name: string;
  colorHex: string;
  textureId: string;
  fontFamily: string;
  fontSize: number;
  opacity: number;
  defaultLightweight: boolean;
}

export interface CustomTexture {
  id: string;
  name: string;
  sha256: string;
  ext: string;
  createdAt: number;
}

export interface HotkeyConfig {
  newNote: string;
  toggleDock: string;
  toggleLightweight: string;
  toggleAllNotes: string;
  lockVault: string;
}

export interface MediaAsset {
  sha256: string;
  ext: string;
  mimeType: string;
  byteSize: number;
  width: number | null;
  height: number | null;
  posterSha256: string | null;
  isEncrypted: boolean;
  createdAt: number;
}

export interface AppSettings {
  globalLightweightMode: boolean;
  minimizeToTray: boolean;
  autoCategorizeProgram: boolean;
  contextAutoSurface: boolean;
  excludedApps: string[];
  autoLockMinutes: number;
  dockViewMode: "masonry" | "list";
  hotkeys: HotkeyConfig;
  compressImagesToWebp: boolean;
  webpQuality: number;
  googleClientId: string;
  googleClientSecret: string;
  showNotesInTaskbar: boolean;
  authBrokerUrl: string;
  localSyncFolder: string;
  autoSyncLocalFolder: boolean;
  appTheme: "system" | "light" | "dark";
  autoHideFormatToolbar: boolean;
}

export interface ActiveProgramInfo {
  exe: string;
  friendlyName: string;
  windowTitle: string;
  updatedAt: number;
}

export interface NotesChangedEvent {
  kind: string;
  noteId: string | null;
}

export interface SystemStatus {
  cipherVersion: string;
  journalMode: string;
  noteCount: number;
  openWindowCount: number;
  pendingSyncCount: number;
  isEncryptedVault: boolean;
}

export type PasskeyKind = "webauthn_prf" | "windows_hello_dpapi";

export interface AuthCapabilities {
  webauthnApiVersion: number;
  windowsHelloAvailable: boolean;
}

export interface VaultStatus {
  encrypted: boolean;
  isLocked: boolean;
  hasPasswordSlot: boolean;
  hasPasskeySlot: boolean;
  passkeyKind: PasskeyKind | null;
  hasRecoveryPhraseSlot: boolean;
  hasGoogleRecoverySlot: boolean;
  authCapabilities: AuthCapabilities;
  dbHeaderEncrypted: boolean;
  dbPathDisplay: string;
}

export interface EnableVaultResult {
  status: VaultStatus;
  recoveryPhrase: string;
}

export interface GoogleAuthStatus {
  signedIn: boolean;
  email: string | null;
  hasClientId: boolean;
  hasBuiltinClient: boolean;
  hasAuthBroker: boolean;
  ready: boolean;
}

export interface SyncReport {
  pulled: number;
  pushed: number;
  conflicts: number;
  pendingRemaining: number;
  lastSyncedAt: number;
  errors: string[];
}

export type ConflictResolution = "keep_mine" | "keep_server" | "keep_both";
export type MirrorMode = "auto" | "overwrite_existing" | "create_new";
export type ShareRole = "private" | "reader" | "commenter" | "writer";

export interface MirrorDocResult {
  status: "mirrored" | "external_edit_detected" | string;
  docId: string;
  docUrl: string;
  revisionId: string | null;
}

export interface ShareDocResult {
  docId: string;
  docUrl: string;
  role: ShareRole;
}

export interface RemoteNotePayload {
  id: string;
  title: string;
  plainText: string;
  colorHex: string;
  tags: string[];
  updatedAt: number;
}

export interface UpdateCheckResult {
  available: boolean;
  currentVersion: string;
  version: string | null;
  notes: string | null;
  pubDate: string | null;
  usingPrivateToken: boolean;
  authSource: "public" | "saved_token" | "gh_cli" | string;
}

export interface UpdaterAuthInfo {
  hasSavedToken: boolean;
  hasGhCliToken: boolean;
}

export interface UpdateProgressEvent {
  event: "started" | "progress" | "installing" | string;
  downloaded: number;
  total: number | null;
  percent: number | null;
}
