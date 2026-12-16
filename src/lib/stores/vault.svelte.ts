import { api } from "../api/tauri";
import type { VaultStatus } from "../api/types";

class VaultStore {
  status = $state<VaultStatus | null>(null);

  async refresh(): Promise<VaultStatus> {
    const s = await api.getVaultStatus();
    this.status = s;
    return s;
  }
}

export const vaultStore = new VaultStore();
