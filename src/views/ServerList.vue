<script setup>
import { onMounted, ref } from "vue";
import { useRouter } from "vue-router";
import { useI18n } from "vue-i18n";
import { useServersStore } from "../stores/servers.js";
import AddServerDialog from "../components/AddServerDialog.vue";

const { t } = useI18n();
const router = useRouter();
const servers = useServersStore();

const showAdd = ref(false);

onMounted(() => servers.fetch());

function open(id) {
  router.push({ name: "dashboard", params: { id } });
}

async function remove(id, ev) {
  ev.stopPropagation();
  if (!confirm(t("servers.confirmRemove"))) return;
  await servers.remove(id);
}
</script>

<template>
  <div class="stack">
    <div class="header-row">
      <h2 class="title">{{ t("servers.title") }}</h2>
      <button class="primary" @click="showAdd = true">
        + {{ t("common.add") }}
      </button>
    </div>

    <p v-if="servers.error" class="error">{{ servers.error }}</p>

    <p v-if="!servers.loading && servers.items.length === 0" class="muted">
      {{ t("servers.empty") }}<br />
      <span class="subtitle">{{ t("servers.emptyHint") }}</span>
    </p>

    <ul class="server-grid">
      <li
        v-for="s in servers.items"
        :key="s.id"
        class="card server-card"
        @click="open(s.id)"
      >
        <div class="stack" style="gap: 0.25rem">
          <strong>{{ s.label }}</strong>
          <span class="subtitle">{{ s.username }}@{{ s.host }}:{{ s.port }}</span>
        </div>
        <button class="danger small" @click="remove(s.id, $event)">
          {{ t("common.remove") }}
        </button>
      </li>
    </ul>

    <AddServerDialog v-if="showAdd" @close="showAdd = false" />
  </div>
</template>

<style scoped>
.header-row {
  display: flex;
  justify-content: space-between;
  align-items: center;
}

.server-grid {
  list-style: none;
  padding: 0;
  margin: 0;
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(260px, 1fr));
  gap: 0.75rem;
}

.server-card {
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: 1rem;
  cursor: pointer;
  transition: border-color 0.15s, transform 0.15s;
}

.server-card:hover {
  border-color: var(--accent);
  transform: translateY(-1px);
}

button.small {
  padding: 0.3rem 0.55rem;
  font-size: 0.75rem;
}
</style>
