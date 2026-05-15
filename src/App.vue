<script setup>
import { onMounted, ref } from "vue";
import { useI18n } from "vue-i18n";
import { setLocale } from "./i18n.js";
import { useVaultStore } from "./stores/vault.js";
import UnlockDialog from "./components/UnlockDialog.vue";

const { t, locale } = useI18n();
const vault = useVaultStore();
const ready = ref(false);

onMounted(async () => {
  await vault.refreshStatus();
  ready.value = true;
});

function switchLocale() {
  const next = locale.value === "pt" ? "en" : "pt";
  setLocale(next);
}
</script>

<template>
  <div class="app-shell">
    <header class="app-header">
      <div class="row">
        <h1 class="title">{{ t("app.title") }}</h1>
        <span class="subtitle">{{ t("app.subtitle") }}</span>
      </div>
      <div class="row">
        <button class="lang-btn" @click="switchLocale">
          {{ locale === "pt" ? "EN" : "PT" }}
        </button>
      </div>
    </header>

    <main class="app-main">
      <template v-if="ready">
        <UnlockDialog v-if="!vault.unlocked" />
        <router-view v-else />
      </template>
      <p v-else class="muted">{{ t("common.loading") }}</p>
    </main>
  </div>
</template>

<style scoped>
.app-shell {
  display: flex;
  flex-direction: column;
  height: 100%;
}

.app-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding: 0.75rem 1.25rem;
  border-bottom: 1px solid var(--border);
  background: var(--bg-elev);
}

.app-main {
  flex: 1;
  overflow: auto;
  padding: 1.25rem;
}

.lang-btn {
  padding: 0.35rem 0.6rem;
  font-size: 0.75rem;
  font-weight: 600;
  letter-spacing: 0.05em;
}
</style>
