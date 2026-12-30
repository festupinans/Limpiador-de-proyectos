import { useEffect, useRef } from "react";
import type { Account, Language, Theme } from "./api";
import { AccountSection } from "./AccountSection";
import type { Texts } from "./i18n";

interface Props {
  language: Language;
  theme: Theme;
  permanent: boolean;
  account: Account | null;
  canLogIn: boolean;
  t: Texts;
  onLanguage: (language: Language) => void;
  onTheme: (theme: Theme) => void;
  onPermanent: (permanent: boolean) => void;
  onAccount: (account: Account | null) => void;
  onClose: () => void;
}

export function SettingsDialog(props: Props) {
  const { language, theme, permanent, account, canLogIn, t } = props;
  const { onLanguage, onTheme, onPermanent, onAccount, onClose } = props;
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
      <label className="row">
        {t.whenCleaning}
        <select
          value={permanent ? "delete" : "trash"}
          onChange={(e) => onPermanent(e.target.value === "delete")}
        >
          <option value="trash">{t.toTrash}</option>
          <option value="delete">{t.permanently}</option>
        </select>
      </label>
      {(canLogIn || account) && <AccountSection account={account} t={t} onAccount={onAccount} />}
      <footer>
        <button onClick={() => dialog.current?.close()}>{t.close}</button>
      </footer>
    </dialog>
  );
}
