import i18n from "i18next";
import { initReactI18next } from "react-i18next";

import { bootstrapLocale } from "@/lib/locale";
import de from "@/locales/de/common.json";
import deKnowledge from "@/locales/de/knowledge.json";
import en from "@/locales/en/common.json";
import enKnowledge from "@/locales/en/knowledge.json";
import fr from "@/locales/fr/common.json";
import frKnowledge from "@/locales/fr/knowledge.json";
import pl from "@/locales/pl/common.json";
import plKnowledge from "@/locales/pl/knowledge.json";

const lng = bootstrapLocale();

void i18n.use(initReactI18next).init({
  resources: {
    en: { common: en, knowledge: enKnowledge },
    pl: { common: pl, knowledge: plKnowledge },
    de: { common: de, knowledge: deKnowledge },
    fr: { common: fr, knowledge: frKnowledge },
  },
  lng,
  fallbackLng: "en",
  ns: ["common", "knowledge"],
  defaultNS: "common",
  interpolation: { escapeValue: false },
});

export default i18n;
