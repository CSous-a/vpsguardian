<script setup>
import { ref, onMounted, onBeforeUnmount, computed } from "vue";
import { useRouter } from "vue-router";
import { useI18n } from "vue-i18n";
import { invoke } from "@tauri-apps/api/core";
import { useServersStore } from "../stores/servers.js";
import MetricCard from "../components/MetricCard.vue";
import { formatBytes, formatUptime, percent } from "../composables/format.js";

const props = defineProps({ id: { type: String, required: true } });
const { t } = useI18n();
const router = useRouter();
const servers = useServersStore();

const sysInfo = ref(null);
const snapshot = ref(null);
const error = ref(null);
const lastUpdate = ref(null);
const now = ref(Date.now());
const isActive = ref(isWindowActive());

let pollTimer = null;
let clockTimer = null;
let pollInFlight = false;

function isWindowActive() {
  return document.hasFocus() && document.visibilityState !== "hidden";
}

function onActivityChange() {
  const next = isWindowActive();
  if (next && !isActive.value) {
    // Voltou ao foco — atualiza imediato em vez de esperar o próximo tick.
    isActive.value = true;
    poll();
  } else {
    isActive.value = next;
  }
}

async function loadOnce() {
  try {
    const [info, snap] = await Promise.all([
      invoke("fetch_system_info", { id: props.id }),
      invoke("fetch_metrics", { id: props.id }),
    ]);
    sysInfo.value = info;
    snapshot.value = snap;
    error.value = null;
    lastUpdate.value = Date.now();
  } catch (e) {
    error.value = String(e);
  }
}

async function poll() {
  if (!isActive.value || pollInFlight) return;
  pollInFlight = true;
  try {
    snapshot.value = await invoke("fetch_metrics", { id: props.id });
    error.value = null;
    lastUpdate.value = Date.now();
  } catch (e) {
    error.value = String(e);
  } finally {
    pollInFlight = false;
  }
}

onMounted(async () => {
  if (servers.items.length === 0) await servers.fetch();
  await loadOnce();
  pollTimer = setInterval(poll, 2000);
  clockTimer = setInterval(() => (now.value = Date.now()), 1000);
  window.addEventListener("focus", onActivityChange);
  window.addEventListener("blur", onActivityChange);
  document.addEventListener("visibilitychange", onActivityChange);
});

onBeforeUnmount(() => {
  if (pollTimer) clearInterval(pollTimer);
  if (clockTimer) clearInterval(clockTimer);
  window.removeEventListener("focus", onActivityChange);
  window.removeEventListener("blur", onActivityChange);
  document.removeEventListener("visibilitychange", onActivityChange);
});

const server = computed(() => servers.findById(props.id));

const cpuPct = computed(() =>
  snapshot.value ? snapshot.value.cpu.total_usage_pct : null,
);
const memPct = computed(() => {
  if (!snapshot.value) return null;
  return percent(snapshot.value.memory.used_bytes, snapshot.value.memory.total_bytes);
});
const swapPct = computed(() => {
  if (!snapshot.value) return null;
  const m = snapshot.value.memory;
  if (!m.swap_total_bytes) return 0;
  return percent(m.swap_used_bytes, m.swap_total_bytes);
});

const updatedAgo = computed(() => {
  if (!lastUpdate.value) return null;
  return Math.max(0, Math.round((now.value - lastUpdate.value) / 1000));
});
</script>

<template>
  <div class="stack">
    <div class="header-row">
      <div class="row" style="gap: 0.5rem">
        <button @click="router.push({ name: 'servers' })">
          ← {{ t("common.back") }}
        </button>
        <h2 class="title" style="margin: 0">
          {{ server?.label || t("dashboard.system") }}
        </h2>
      </div>
      <div class="row" style="gap: 0.5rem">
        <span v-if="!isActive" class="paused-badge">
          ⏸ {{ t("dashboard.paused") }}
        </span>
        <span v-if="updatedAgo != null" class="subtitle">
          {{ t("dashboard.lastUpdate", { seconds: updatedAgo }) }}
        </span>
      </div>
    </div>

    <p v-if="error" class="error">{{ error }}</p>

    <template v-if="snapshot && sysInfo">
      <section class="card system-card">
        <h3 class="section-title">{{ t("dashboard.system") }}</h3>
        <div class="kv-grid">
          <div><span class="muted">{{ t("dashboard.hostname") }}</span><strong>{{ sysInfo.hostname }}</strong></div>
          <div><span class="muted">{{ t("dashboard.os") }}</span><strong>{{ sysInfo.os_name }} {{ sysInfo.os_version }}</strong></div>
          <div><span class="muted">{{ t("dashboard.kernel") }}</span><strong>{{ sysInfo.kernel }}</strong></div>
          <div><span class="muted">{{ t("dashboard.uptime") }}</span><strong>{{ formatUptime(snapshot.uptime_secs, t) }}</strong></div>
        </div>
      </section>

      <div class="metric-grid">
        <MetricCard
          :title="t('dashboard.cpuUsage')"
          :primary="cpuPct != null ? cpuPct.toFixed(1) + '%' : '—'"
          :secondary="t('dashboard.cores') + ': ' + snapshot.cpu.cores"
          :percent="cpuPct"
        />
        <MetricCard
          :title="t('dashboard.load')"
          :primary="`${snapshot.load.one.toFixed(2)} / ${snapshot.load.five.toFixed(2)} / ${snapshot.load.fifteen.toFixed(2)}`"
          secondary="1 / 5 / 15 min"
        />
        <MetricCard
          :title="t('dashboard.ramUsage')"
          :primary="`${formatBytes(snapshot.memory.used_bytes)} / ${formatBytes(snapshot.memory.total_bytes)}`"
          :secondary="formatBytes(snapshot.memory.free_bytes) + ' ' + t('dashboard.free')"
          :percent="memPct"
        />
        <MetricCard
          v-if="snapshot.memory.swap_total_bytes > 0"
          :title="t('dashboard.swapUsage')"
          :primary="`${formatBytes(snapshot.memory.swap_used_bytes)} / ${formatBytes(snapshot.memory.swap_total_bytes)}`"
          :percent="swapPct"
        />
      </div>

      <section>
        <h3 class="section-title">{{ t("dashboard.disks") }}</h3>
        <div class="metric-grid">
          <MetricCard
            v-for="d in snapshot.disks"
            :key="d.mount"
            :title="d.mount"
            :primary="`${formatBytes(d.used_bytes)} / ${formatBytes(d.total_bytes)}`"
            :secondary="d.device"
            :percent="percent(d.used_bytes, d.total_bytes)"
          />
        </div>
      </section>
    </template>

    <p v-else-if="!error" class="muted">{{ t("common.loading") }}</p>
  </div>
</template>

<style scoped>
.header-row {
  display: flex;
  justify-content: space-between;
  align-items: center;
}

.section-title {
  font-size: 0.85rem;
  text-transform: uppercase;
  letter-spacing: 0.05em;
  color: var(--text-dim);
  margin: 0.5rem 0;
}

.system-card {
  display: flex;
  flex-direction: column;
  gap: 0.5rem;
}

.kv-grid {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(220px, 1fr));
  gap: 0.5rem 1.25rem;
}
.kv-grid div {
  display: flex;
  flex-direction: column;
}
.kv-grid .muted {
  font-size: 0.75rem;
  text-transform: uppercase;
  letter-spacing: 0.05em;
}

.metric-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(220px, 1fr));
  gap: 0.75rem;
}

.paused-badge {
  font-size: 0.75rem;
  padding: 0.25rem 0.55rem;
  border-radius: 999px;
  background: var(--bg-elev-2);
  color: var(--warn);
  border: 1px solid var(--border);
}
</style>
