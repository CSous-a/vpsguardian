<script setup>
import { ref, computed } from "vue";
import { useI18n } from "vue-i18n";
import { useVaultStore } from "../stores/vault.js";

const { t } = useI18n();
const vault = useVaultStore();

const password = ref("");
const confirm = ref("");
const busy = ref(false);
const error = ref(null);

const isCreate = computed(() => !vault.exists);

async function submit() {
  error.value = null;

  if (isCreate.value) {
    if (password.value.length < 8) {
      error.value = t("vault.passwordTooShort");
      return;
    }
    if (password.value !== confirm.value) {
      error.value = t("vault.passwordMismatch");
      return;
    }
  }

  busy.value = true;
  try {
    if (isCreate.value) {
      await vault.create(password.value);
    } else {
      await vault.unlock(password.value);
    }
    password.value = "";
    confirm.value = "";
  } catch (e) {
    error.value = isCreate.value ? String(e) : t("vault.wrongPassword");
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <div class="dialog-wrap">
    <div class="card dialog">
      <h2 class="title">
        {{ isCreate ? t("vault.createTitle") : t("vault.unlockTitle") }}
      </h2>
      <p class="subtitle">
        {{ isCreate ? t("vault.createSubtitle") : t("vault.unlockSubtitle") }}
      </p>

      <form class="stack" @submit.prevent="submit">
        <div>
          <label>{{ t("vault.masterPassword") }}</label>
          <input
            v-model="password"
            type="password"
            autocomplete="current-password"
            autofocus
          />
        </div>
        <div v-if="isCreate">
          <label>{{ t("vault.confirmPassword") }}</label>
          <input v-model="confirm" type="password" />
        </div>

        <p v-if="error" class="error">{{ error }}</p>

        <button class="primary" type="submit" :disabled="busy">
          {{ isCreate ? t("vault.create") : t("common.unlock") }}
        </button>
      </form>
    </div>
  </div>
</template>

<style scoped>
.dialog-wrap {
  display: flex;
  align-items: center;
  justify-content: center;
  min-height: 60vh;
}

.dialog {
  width: min(420px, 92vw);
  display: flex;
  flex-direction: column;
  gap: 1rem;
}
</style>
