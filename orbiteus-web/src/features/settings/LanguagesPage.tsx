import { useTranslation } from "react-i18next";

const LANGS = [
  { code: "en", label: "English" },
  { code: "pl", label: "Polski" },
  { code: "de", label: "Deutsch" },
  { code: "fr", label: "Français" },
];

export function LanguagesPage() {
  const { i18n } = useTranslation();
  return (
    <div>
      <h1 className="mb-4 text-xl font-semibold">Languages</h1>
      <ul className="space-y-2">
        {LANGS.map((l) => (
          <li key={l.code}>
            <button
              className="rounded border px-3 py-1 text-sm"
              onClick={() => void i18n.changeLanguage(l.code)}
            >
              {l.label}
            </button>
          </li>
        ))}
      </ul>
    </div>
  );
}
