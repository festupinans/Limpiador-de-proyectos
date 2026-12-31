import { useEffect, useRef, useState, type FormEvent } from "react";
import type { Texts } from "./i18n";

interface Props {
  t: Texts;
  onClone: (url: string) => void;
  onClose: () => void;
}

export function CloneDialog({ t, onClone, onClose }: Props) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [url, setUrl] = useState("");
  useEffect(() => {
    if (!dialog.current?.open) dialog.current?.showModal();
  }, []);
  const submit = (event: FormEvent) => {
    event.preventDefault();
    dialog.current?.close();
    onClone(url.trim());
  };
  return (
    <dialog ref={dialog} aria-labelledby="clone-title" onClose={onClose}>
      <form className="clone" onSubmit={submit}>
        <h2 id="clone-title">{t.cloneTitle}</h2>
        <input
          autoFocus
          aria-label={t.cloneUrl}
          placeholder="https://github.com/usuario/proyecto.git"
          value={url}
          onChange={(e) => setUrl(e.target.value)}
        />
        <p className="muted">{t.cloneHint}</p>
        <footer>
          <button type="button" onClick={() => dialog.current?.close()}>
            {t.cancel}
          </button>
          <button className="primary" disabled={!url.trim()}>
            {t.chooseFolder}
          </button>
        </footer>
      </form>
    </dialog>
  );
}
