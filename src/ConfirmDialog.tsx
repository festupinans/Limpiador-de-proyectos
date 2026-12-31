import { useEffect, useRef } from "react";
import type { Texts } from "./i18n";

interface Props {
  title: string;
  hint: string;
  confirm: string;
  /** Archivos a los que afecta. */
  files?: string[];
  t: Texts;
  onConfirm: () => void;
  onClose: () => void;
}

/** Pide confirmar una acción que descarta trabajo. */
export function ConfirmDialog({ title, hint, confirm, files, t, onConfirm, onClose }: Props) {
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    if (!dialog.current?.open) dialog.current?.showModal();
  }, []);
  return (
    <dialog ref={dialog} aria-labelledby="confirm-title" onClose={onClose}>
      <h2 id="confirm-title">{title}</h2>
      {files && (
        <ul>
          {files.map((file) => (
            <li key={file} className="path">
              {file}
            </li>
          ))}
        </ul>
      )}
      <p>{hint}</p>
      <footer>
        <button onClick={() => dialog.current?.close()}>{t.cancel}</button>
        <button
          className="danger"
          onClick={() => {
            dialog.current?.close();
            onConfirm();
          }}
        >
          {confirm}
        </button>
      </footer>
    </dialog>
  );
}
