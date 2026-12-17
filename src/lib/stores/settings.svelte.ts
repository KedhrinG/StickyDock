import { api } from "../api/tauri";
import type {
  AppSettings,
  CustomTexture,
  SystemStatus,
  ThemePreset,
} from "../api/types";

const DEFAULT_SETTINGS: AppSettings = {
  globalLightweightMode: false,
  minimizeToTray: true,
  autoCategorizeProgram: false,
  contextAutoSurface: false,
  excludedApps: ["explorer.exe", "ShellExperienceHost.exe", "SearchHost.exe"],
  autoLockMinutes: 0,
  dockViewMode: "masonry",
  hotkeys: {
    newNote: "Ctrl+Alt+N",
    toggleDock: "Ctrl+Alt+D",
    toggleLightweight: "Ctrl+Alt+L",
    toggleAllNotes: "Ctrl+Alt+H",
    lockVault: "Ctrl+Alt+Shift+L",
  },
  compressImagesToWebp: true,
  webpQuality: 0.85,
  googleClientId: "",
  googleClientSecret: "",
  showNotesInTaskbar: true,
  authBrokerUrl: "",
  localSyncFolder: "",
  autoSyncLocalFolder: true,
  appTheme: "system",
  autoHideFormatToolbar: true,
};

class SettingsStore {
  settings = $state<AppSettings>(DEFAULT_SETTINGS);
  presets = $state<ThemePreset[]>([]);
  customTextures = $state<CustomTexture[]>([]);
  status = $state<SystemStatus | null>(null);

  async load() {
    const [settings, presets, textures] = await Promise.all([
      api.getSettings(),
      api.listThemePresets(),
      api.listCustomTextures(),
    ]);
    this.settings = settings;
    this.presets = presets;
    this.customTextures = textures;
  }

  async refreshPresets() {
    this.presets = await api.listThemePresets();
  }

  async refreshTextures() {
    this.customTextures = await api.listCustomTextures();
  }

  async refreshStatus() {
    this.status = await api.getSystemStatus();
  }

  async updateSettings(patch: Partial<AppSettings>) {
    const next: AppSettings = { ...this.settings, ...patch };
    this.settings = await api.saveSettings(next);
  }
}

export const settingsStore = new SettingsStore();
