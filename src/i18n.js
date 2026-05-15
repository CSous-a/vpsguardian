import { createI18n } from "vue-i18n";
import pt from "./locales/pt.json";
import en from "./locales/en.json";

const stored = localStorage.getItem("vpsg.locale");
const browser = navigator.language?.toLowerCase().startsWith("pt") ? "pt" : "en";

const i18n = createI18n({
  legacy: false,
  locale: stored || browser || "pt",
  fallbackLocale: "en",
  messages: { pt, en },
});

export default i18n;

export function setLocale(locale) {
  i18n.global.locale.value = locale;
  localStorage.setItem("vpsg.locale", locale);
  document.documentElement.lang = locale === "pt" ? "pt-BR" : "en";
}
