import { useEffect, useRef } from "react";
import type { Language, Theme } from "./api";
import type { Texts } from "./i18n";

interface Props {
  language: Language;
  theme: Theme;
  t: Texts;
  onLanguage: (language: Language) => void;
  onTheme: (theme: Theme) => void;
  onClose: () => void;
}

export function SettingsDialog({ language, theme, t, onLanguage, onTheme, onClose }: Props) {
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    if (!dialog.current?.open) dialog.current?.showModal();
  }, []);
  return (
    <dialog ref={dialog} className="settings" aria-labelledby="settings-title" onClose={onClose}>
      <h2 id="settings-title">{t.settings}</h2>
      <label className="row">
        {t.language}
        <select value={language} onChange={(e) => onLanguage(e.target.value as Language)}>
          <option value="es">Español</option>
          <option value="en">English</option>
        </select>
      </label>
      <label className="row">
        {t.theme}
        <select value={theme} onChange={(e) => onTheme(e.target.value as Theme)}>
          {(["system", "light", "dark"] as const).map((name) => (
            <option key={name} value={name}>
              {t.themeName[name]}
            </option>
          ))}
        </select>
      </label>
      <footer>
        <button onClick={() => dialog.current?.close()}>{t.close}</button>
      </footer>
    </dialog>
  );
}
