<script setup>
import { ref } from "vue";
import { useI18n } from "vue-i18n";
import { useServersStore } from "../stores/servers.js";

const emit = defineEmits(["close", "added"]);
const { t } = useI18n();
const servers = useServersStore();

const form = ref({
  label: "",
  host: "",
  port: 22,
  username: "root",
  authMethod: "password",
  password: "",
  keyPath: "",
  keyPassphrase: "",
});

const busy = ref(false);
const error = ref(null);

async function submit() {
  error.value = null;
  busy.value = true;
  try {
    const input = {
      label: form.value.label.trim() || form.value.host,
      host: form.value.host.trim(),
      port: Number(form.value.port) || 22,
      username: form.value.username.trim(),
      auth:
        form.value.authMethod === "password"
          ? { kind: "password", value: form.value.password }
          : {
              kind: "key",
              path: form.value.keyPath,
              passphrase: form.value.keyPassphrase || null,
            },
    };
    const created = await servers.add(input);
    emit("added", created);
    emit("close");
  } catch (e) {
    error.value = String(e);
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <div class="overlay" @click.self="emit('close')">
    <div class="card dialog">
      <h2 class="title">{{ t("servers.addServer") }}</h2>

      <form class="stack" @submit.prevent="submit">
        <div>
          <label>{{ t("servers.label") }}</label>
          <input v-model="form.label" :placeholder="t('servers.labelPlaceholder')"  />
        </div>

        <div class="grid-2">
          <div>
            <label>{{ t("servers.host") }}</label>
            <input
              v-model="form.host"
              :placeholder="t('servers.hostPlaceholder')"
              required
            />
          </div>
          <div>
            <label>{{ t("servers.port") }}</label>
            <input v-model.number="form.port" type="number" min="1" max="65535" />
          </div>
        </div>

        <div>
          <label>{{ t("servers.username") }}</label>
          <input
            v-model="form.username"
            :placeholder="t('servers.usernamePlaceholder')"
            required
          />
        </div>

        <div>
          <label>{{ t("servers.authMethod") }}</label>
          <div class="row">
            <label class="radio">
              <input v-model="form.authMethod" type="radio" value="password" />
              {{ t("servers.authPassword") }}
            </label>
            <label class="radio">
              <input v-model="form.authMethod" type="radio" value="key" />
              {{ t("servers.authKey") }}
            </label>
          </div>
        </div>

        <template v-if="form.authMethod === 'password'">
          <div>
            <label>{{ t("servers.password") }}</label>
            <input
              v-model="form.password"
              type="password"
              autocomplete="new-password"
            />
          </div>
        </template>
        <template v-else>
          <div>
            <label>{{ t("servers.keyPath") }}</label>
            <input v-model="form.keyPath" placeholder="~/.ssh/id_ed25519" />
          </div>
          <div>
            <label>{{ t("servers.keyPassphrase") }}</label>
            <input v-model="form.keyPassphrase" type="password" />
          </div>
        </template>

        <p v-if="error" class="error">{{ error }}</p>

        <div class="actions">
          <button type="button" @click="emit('close')">
            {{ t("common.cancel") }}
          </button>
          <button class="primary" type="submit" :disabled="busy">
            {{ t("common.save") }}
          </button>
        </div>
      </form>
    </div>
  </div>
</template>

<style scoped>
.overlay {
  position: fixed;
  inset: 0;
  background: rgba(0, 0, 0, 0.55);
  display: flex;
  align-items: center;
  justify-content: center;
  z-index: 100;
}

.dialog {
  width: min(520px, 92vw);
  display: flex;
  flex-direction: column;
  gap: 1rem;
  max-height: 90vh;
  overflow: auto;
}

.grid-2 {
  display: grid;
  grid-template-columns: 1fr 120px;
  gap: 0.75rem;
}

.radio {
  display: flex;
  gap: 0.4rem;
  align-items: center;
  font-size: 0.85rem;
  color: var(--text);
  cursor: pointer;
}

.radio input {
  width: auto;
}

.actions {
  display: flex;
  justify-content: flex-end;
  gap: 0.5rem;
}
</style>
