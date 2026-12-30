import { useCallback, useState, type FormEvent } from "react";
import { gitFileDiff, type ChangedFile, type GitStatus } from "./api";
import { isNestedRepository, maybeSecret } from "./commitFiles";
import { DiffView } from "./DiffView";
import type { Texts } from "./i18n";
import type { GitAction } from "./Repository";

/** Commit que el usuario está preparando. */
export interface Draft {
  title: string;
  description: string;
  /** Solo los archivos que marcó o desmarcó. */
  chosen: Readonly<Record<string, boolean>>;
}

interface Props {
  project: string;
  git: GitStatus;
  draft: Draft;
  busy: GitAction | null;
  t: Texts;
  onDraft: (draft: Draft) => void;
  onCommit: (message: string, files: ChangedFile[]) => void;
}

export function Changes({ project, git, draft, busy, t, onDraft, onCommit }: Props) {
  const [selected, setSelected] = useState<string | null>(null);
  const file = git.files.find((f) => f.path === selected);

  // Depende de `git` para volver a leer la diferencia cuando el estado se actualiza.
  const request = useCallback(() => gitFileDiff(project, file!), [project, file, git]);

  if (git.files.length === 0) return <p>{t.noChanges}</p>;

  const isChosen = (f: ChangedFile) =>
    !isNestedRepository(f) && (draft.chosen[f.path] ?? !maybeSecret(f));
  const chosen = git.files.filter(isChosen);
  const conflicted = git.files.some((f) => f.change === "conflicted");
  const hidden = git.fileCount - git.files.length;
  const allChosen = chosen.length === git.files.filter((f) => !isNestedRepository(f)).length;

  const toggleAll = () =>
    onDraft({
      ...draft,
      chosen: Object.fromEntries(git.files.map((f) => [f.path, !allChosen])),
    });

  const submit = (event: FormEvent) => {
    event.preventDefault();
    const parts = [draft.title.trim(), draft.description.trim()];
    onCommit(parts.filter(Boolean).join("\n\n"), chosen);
  };

  return (
    <div className="split">
      <div className="changes">
        <label className="all">
          <input type="checkbox" checked={allChosen} onChange={toggleAll} />
          {t.allFiles}
        </label>
        <ul>
          {git.files.map((f) => (
            <li key={f.path} className="file">
              <input
                type="checkbox"
                aria-label={f.path}
                checked={isChosen(f)}
                disabled={isNestedRepository(f)}
                onChange={() =>
                  onDraft({ ...draft, chosen: { ...draft.chosen, [f.path]: !isChosen(f) } })
                }
              />
              <button
                className="item"
                aria-current={f.path === selected}
                title={f.path}
                onClick={() => setSelected(f.path)}
              >
                <span className="name">{f.from ? `${f.from} → ${f.path}` : f.path}</span>
                <span className={`change ${f.change}`}>{t.change[f.change]}</span>
                {maybeSecret(f) && <span className="note">{t.secretHint}</span>}
                {isNestedRepository(f) && <span className="note">{t.nestedHint}</span>}
              </button>
            </li>
          ))}
          {hidden > 0 && (
            <li className="warning">
              {hidden} {t.moreFiles}. {t.hiddenNotIncluded}
            </li>
          )}
        </ul>
        <form className="commit" onSubmit={submit}>
          {conflicted && <p className="warning">{t.conflictHint}</p>}
          <input
            aria-label={t.commitTitle}
            placeholder={t.commitTitle}
            value={draft.title}
            onChange={(e) => onDraft({ ...draft, title: e.target.value })}
          />
          <textarea
            aria-label={t.commitDescription}
            placeholder={t.commitDescription}
            value={draft.description}
            onChange={(e) => onDraft({ ...draft, description: e.target.value })}
          />
          <button
            className="primary"
            disabled={busy !== null || conflicted || !draft.title.trim() || chosen.length === 0}
          >
            {t.commitButton} ({chosen.length} {chosen.length === 1 ? t.oneFile : t.files})
          </button>
        </form>
      </div>
      <div className="content">
        {file ? <DiffView request={request} t={t} /> : <p>{t.chooseFile}</p>}
      </div>
    </div>
  );
}
