import { useCallback, useEffect, useState } from "react";
import {
  gitCommitDiff,
  gitHistory,
  load,
  type Commit,
  type GitStatus,
  type Language,
  type Loadable,
} from "./api";
import { DiffView } from "./DiffView";
import { ErrorText } from "./ErrorText";
import { texts } from "./i18n";

interface Props {
  project: string;
  git: GitStatus;
  language: Language;
}

export function History({ project, git, language }: Props) {
  const t = texts[language];
  const [commits, setCommits] = useState<Loadable<Commit[]>>({ status: "loading" });
  const [selected, setSelected] = useState<string | null>(null);

  // Depende de `git` para mostrar los commits hechos fuera de la aplicación.
  useEffect(() => {
    let current = true;
    void load(gitHistory(project)).then((result) => {
      if (current) setCommits(result);
    });
    return () => {
      current = false;
    };
  }, [project, git]);

  const request = useCallback(() => gitCommitDiff(project, selected!), [project, selected]);

  if (commits.status === "loading") return <p>{t.loading}</p>;
  if (commits.status === "error") {
    return (
      <p>
        <ErrorText error={commits.error} t={t} />
      </p>
    );
  }
  if (commits.value.length === 0) return <p>{t.noCommits}</p>;
  return (
    <div className="split">
      <ul>
        {commits.value.map((c) => (
          <li key={c.hash}>
            <button
              className="item"
              aria-current={c.hash === selected}
              onClick={() => setSelected(c.hash)}
            >
              <span className="name">{c.subject}</span>
              <span className="muted">
                {c.author} · {new Date(c.date).toLocaleDateString(language)}
                {c.local && <span className="local"> · {t.notPushed}</span>}
              </span>
            </button>
          </li>
        ))}
      </ul>
      <div className="content">
        {selected ? <DiffView request={request} t={t} /> : <p>{t.chooseCommit}</p>}
      </div>
    </div>
  );
}
