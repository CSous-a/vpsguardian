<script setup>
const props = defineProps({
  title: { type: String, required: true },
  primary: { type: String, default: "" },
  secondary: { type: String, default: "" },
  percent: { type: Number, default: null },
});

function barColor(p) {
  if (p == null) return "var(--accent)";
  if (p >= 90) return "var(--danger)";
  if (p >= 75) return "var(--warn)";
  return "var(--ok)";
}
</script>

<template>
  <div class="card metric-card">
    <div class="metric-head">
      <span class="metric-title">{{ title }}</span>
      <span v-if="percent != null" class="metric-pct">
        {{ percent.toFixed(0) }}%
      </span>
    </div>
    <div class="metric-primary">{{ primary }}</div>
    <div v-if="secondary" class="metric-secondary">{{ secondary }}</div>
    <div v-if="percent != null" class="bar">
      <div
        class="bar-fill"
        :style="{ width: percent + '%', background: barColor(percent) }"
      />
    </div>
  </div>
</template>

<style scoped>
.metric-card {
  display: flex;
  flex-direction: column;
  gap: 0.5rem;
}
.metric-head {
  display: flex;
  justify-content: space-between;
  align-items: baseline;
}
.metric-title {
  color: var(--text-dim);
  font-size: 0.8rem;
  text-transform: uppercase;
  letter-spacing: 0.05em;
}
.metric-pct {
  font-weight: 600;
  font-size: 0.9rem;
}
.metric-primary {
  font-size: 1.45rem;
  font-weight: 600;
}
.metric-secondary {
  color: var(--text-dim);
  font-size: 0.85rem;
}
.bar {
  margin-top: 0.25rem;
  height: 6px;
  background: var(--bg-elev-2);
  border-radius: 999px;
  overflow: hidden;
}
.bar-fill {
  height: 100%;
  transition: width 0.4s ease, background 0.3s;
}
</style>
