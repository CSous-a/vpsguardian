import { defineStore } from "pinia";
import { invoke } from "@tauri-apps/api/core";

export const useVaultStore = defineStore("vault", {
  state: () => ({
    exists: false,
    unlocked: false,
    lastError: null,
  }),
  actions: {
    async refreshStatus() {
      try {
        const status = await invoke("vault_status");
        this.exists = status.exists;
        this.unlocked = status.unlocked;
        this.lastError = null;
      } catch (e) {
        this.lastError = String(e);
      }
    },
    async create(password) {
      await invoke("vault_create", { password });
      this.exists = true;
      this.unlocked = true;
      this.lastError = null;
    },
    async unlock(password) {
      await invoke("vault_unlock", { password });
      this.unlocked = true;
      this.lastError = null;
    },
    async lock() {
      await invoke("vault_lock");
      this.unlocked = false;
    },
  },
});
