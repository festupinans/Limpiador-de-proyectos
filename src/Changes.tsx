import { useCallback, useState, type FormEvent } from "react";
import { gitFileDiff, type ChangedFile, type GitStatus, type Keep } from "./api";
import { ConfirmDialog } from "./ConfirmDialog";
import { groupMeta, isNestedRepository, maybeSecret } from "./commitFiles";
import { DiffView } from "./DiffView";
import { FileName } from "./FileName";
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
  onResolve: (file: string, keep: Keep) => void;
  onDiscard: (files: ChangedFile[]) => void;
}

export function Changes(props: Props) {
  const { project, git, draft, busy, t, onDraft, onCommit, onResolve, onDiscard } = props;
  const [selected, setSelected] = useState<string | null>(null);
  const [discarding, setDiscarding] = useState<ChangedFile[] | null>(null);
  const groups = groupMeta(git.files);
  const shown = groups.find(([f]) => f!.path === selected);

  if (git.files.length === 0) return <p>{t.noChanges}</p>;

  // Un grupo se marca entero: manda la elección de su primer archivo.
  const isChosen = (group: ChangedFile[]) =>
    !isNestedRepository(group[0]!) && (draft.chosen[group[0]!.path] ?? !maybeSecret(group[0]!));
  const chosen = groups.filter(isChosen).flat();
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
        {!git.merging && (
          <label className="all">
            <input type="checkbox" checked={allChosen} onChange={toggleAll} />
            {t.allFiles}
          </label>
        )}
        <ul>
          {groups.map((group) => {
            const [f, meta] = group as [ChangedFile, ChangedFile?];
            return (
              <li key={f.path} className="file">
                {!git.merging && (
                  <input
                    type="checkbox"
                    aria-label={f.path}
                    checked={isChosen(group)}
                    disabled={isNestedRepository(f)}
                    onChange={() =>
                      onDraft({
                        ...draft,
                        chosen: {
                          ...draft.chosen,
                          ...Object.fromEntries(group.map((g) => [g.path, !isChosen(group)])),
                        },
                      })
                    }
                  />
                )}
                <button
                  className="item"
                  aria-current={f.path === selected}
                  title={f.path}
                  onClick={() => setSelected(f.path)}
                >
                  <FileName file={f} withMeta={meta !== undefined} git={git} project={project} t={t} />
                  {maybeSecret(f) && <span className="note">{t.secretHint}</span>}
                  {isNestedRepository(f) && <span className="note">{t.nestedHint}</span>}
                </button>
              </li>
            );
          })}
          {hidden > 0 && (
            <li className="warning">
              {hidden} {t.moreFiles}. {t.hiddenNotIncluded}
            </li>
          )}
        </ul>
        {/* git no deja elegir archivos sueltos mientras se unen ramas. */}
        {!git.merging && (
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
        )}
      </div>
      <div className="content">
        {shown ? (
          <>
            {git.merging && shown[0]!.change === "conflicted" && (
              <div className="actions resolve">
                {(["mine", "theirs", "edited"] as const).map((keep) => (
                  <button
                    key={keep}
                    disabled={busy !== null}
                    onClick={() => onResolve(shown[0]!.path, keep)}
                  >
                    {t.keep[keep]}
                  </button>
                ))}
              </div>
            )}
            {!git.merging && shown[0]!.change !== "conflicted" && !isNestedRepository(shown[0]!) && (
              <button
                className="quiet discard"
                disabled={busy !== null}
                onClick={() => setDiscarding(shown)}
              >
                {t.discard}
              </button>
            )}
            {shown.map((f) => (
              <FileDiff key={f.path} project={project} file={f} git={git} t={t} />
            ))}
          </>
        ) : (
          <p>{t.chooseFile}</p>
        )}
      </div>
      {discarding && (
        <ConfirmDialog
          title={t.discardTitle}
          hint={t.discardHint}
          confirm={t.confirmDiscard}
          files={discarding.map((f) => f.path)}
          t={t}
          onConfirm={() => onDiscard(discarding)}
          onClose={() => setDiscarding(null)}
        />
      )}
    </div>
  );
}

interface FileDiffProps {
  project: string;
  file: ChangedFile;
  git: GitStatus;
  t: Texts;
}

function FileDiff({ project, file, git, t }: FileDiffProps) {
  // Depende de `git` para volver a leer la diferencia cuando el estado se actualiza.
  const request = useCallback(() => gitFileDiff(project, file), [project, file, git]);
  return <DiffView request={request} t={t} />;
}
