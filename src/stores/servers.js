import { defineStore } from "pinia";
import { invoke } from "@tauri-apps/api/core";

export const useServersStore = defineStore("servers", {
  state: () => ({
    items: [],
    loading: false,
    error: null,
  }),
  actions: {
    async fetch() {
      this.loading = true;
      try {
        this.items = await invoke("list_servers");
        this.error = null;
      } catch (e) {
        this.error = String(e);
      } finally {
        this.loading = false;
      }
    },
    async add(input) {
      const created = await invoke("add_server", { input });
      this.items.push(created);
      return created;
    },
    async remove(id) {
      await invoke("remove_server", { id });
      this.items = this.items.filter((s) => s.id !== id);
    },
    async testConnection(id) {
      return await invoke("test_connection", { id });
    },
    findById(id) {
      return this.items.find((s) => s.id === id);
    },
  },
});
