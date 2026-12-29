import { useCallback, useState } from "react";
import { gitFileDiff, type GitStatus } from "./api";
import { DiffView } from "./DiffView";
import type { Texts } from "./i18n";

export function Changes({ project, git, t }: { project: string; git: GitStatus; t: Texts }) {
  const [selected, setSelected] = useState<string | null>(null);
  const file = git.files.find((f) => f.path === selected);

  // Depende de `git` para volver a leer la diferencia cuando el estado se actualiza.
  const request = useCallback(() => gitFileDiff(project, file!), [project, file, git]);

  if (git.files.length === 0) return <p>{t.noChanges}</p>;
  const hidden = git.fileCount - git.files.length;
  return (
    <div className="split">
      <ul>
        {git.files.map((f) => (
          <li key={f.path}>
            <button
              className="item"
              aria-current={f.path === selected}
              title={f.path}
              onClick={() => setSelected(f.path)}
            >
              <span className="name">{f.from ? `${f.from} → ${f.path}` : f.path}</span>
              <span className={`change ${f.change}`}>{t.change[f.change]}</span>
            </button>
          </li>
        ))}
        {hidden > 0 && (
          <li>
            {hidden} {t.moreFiles}
          </li>
        )}
      </ul>
      <div className="content">
        {file ? <DiffView request={request} t={t} /> : <p>{t.chooseFile}</p>}
      </div>
    </div>
  );
}
