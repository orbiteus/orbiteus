import i18n from "i18next";
import { initReactI18next } from "react-i18next";

import de from "@/locales/de/common.json";
import en from "@/locales/en/common.json";
import enInbound from "@/locales/en/inbound.json";
import enKnowledge from "@/locales/en/knowledge.json";
import fr from "@/locales/fr/common.json";
import pl from "@/locales/pl/common.json";
import plInbound from "@/locales/pl/inbound.json";
import plKnowledge from "@/locales/pl/knowledge.json";

void i18n.use(initReactI18next).init({
  resources: {
    en: { common: en, inbound: enInbound, knowledge: enKnowledge },
    pl: { common: pl, inbound: plInbound, knowledge: plKnowledge },
    de: { common: de, inbound: enInbound, knowledge: enKnowledge },
    fr: { common: fr, inbound: enInbound, knowledge: enKnowledge },
  },
  lng: "en",
  fallbackLng: "en",
  ns: ["common", "inbound", "knowledge"],
  defaultNS: "common",
  interpolation: { escapeValue: false },
});

export default i18n;
