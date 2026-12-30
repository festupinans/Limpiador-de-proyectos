import { useEffect, useRef } from "react";
import type { ChangedFile } from "./api";
import type { Texts } from "./i18n";

interface Props {
  files: ChangedFile[];
  t: Texts;
  onConfirm: () => void;
  onClose: () => void;
}

export function DiscardDialog({ files, t, onConfirm, onClose }: Props) {
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    if (!dialog.current?.open) dialog.current?.showModal();
  }, []);
  return (
    <dialog ref={dialog} aria-labelledby="discard-title" onClose={onClose}>
      <h2 id="discard-title">{t.discardTitle}</h2>
      <ul>
        {files.map((f) => (
          <li key={f.path} className="path">
            {f.path}
          </li>
        ))}
      </ul>
      <p>{t.discardHint}</p>
      <footer>
        <button onClick={() => dialog.current?.close()}>{t.cancel}</button>
        <button
          className="danger"
          onClick={() => {
            dialog.current?.close();
            onConfirm();
          }}
        >
          {t.confirmDiscard}
        </button>
      </footer>
    </dialog>
  );
}
