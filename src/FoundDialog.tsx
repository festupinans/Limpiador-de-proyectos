import { useEffect, useRef, useState } from "react";
import type { Found } from "./api";
import type { Texts } from "./i18n";

interface Props {
  found: Found[];
  added: Set<string>;
  t: Texts;
  onAdd: (paths: string[]) => void;
  onClose: () => void;
}

export function FoundDialog({ found, added, t, onAdd, onClose }: Props) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [checked, setChecked] = useState<ReadonlySet<string>>(new Set());
  const available = found.filter((f) => !added.has(f.path)).map((f) => f.path);

  useEffect(() => {
    if (!dialog.current?.open) dialog.current?.showModal();
  }, []);

  const toggle = (path: string) => {
    const next = new Set(checked);
    if (!next.delete(path)) next.add(path);
    setChecked(next);
  };

  return (
    <dialog ref={dialog} aria-labelledby="found-title" onClose={onClose}>
      <h2 id="found-title">{t.foundTitle}</h2>
      {found.length === 0 && <p>{t.foundNone}</p>}
      {available.length > 1 && (
        <label>
          <input
            type="checkbox"
            checked={checked.size === available.length}
            onChange={(e) => setChecked(new Set(e.target.checked ? available : []))}
          />
          {t.selectAll}
        </label>
      )}
      <ul>
        {found.map(({ path, kind }) => (
          <li key={path}>
            <label>
              <input
                type="checkbox"
                disabled={added.has(path)}
                checked={added.has(path) || checked.has(path)}
                onChange={() => toggle(path)}
              />
              <span>
                <span className="path">{path}</span>
                {t.kind[kind]}
                {added.has(path) && ` · ${t.alreadyAdded}`}
              </span>
            </label>
          </li>
        ))}
      </ul>
      <footer>
        <button onClick={() => dialog.current?.close()}>{t.close}</button>
        {available.length > 0 && (
          <button
            className="primary"
            disabled={checked.size === 0}
            onClick={() => onAdd([...checked])}
          >
            {t.addSelected}
          </button>
        )}
      </footer>
    </dialog>
  );
}
