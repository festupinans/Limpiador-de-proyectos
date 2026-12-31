import { useState } from "react";
import { gitAbortMerge, gitFinishMerge, type GitStatus } from "./api";
import { ConfirmDialog } from "./ConfirmDialog";
import type { Texts } from "./i18n";
import type { RunGit } from "./Repository";

interface Props {
  project: string;
  git: GitStatus;
  busy: boolean;
  t: Texts;
  run: RunGit;
}

/** Aparece mientras hay una combinación de ramas sin terminar. */
export function MergeBar({ project, git, busy, t, run }: Props) {
  const [aborting, setAborting] = useState(false);
  const conflicted = git.files.some((f) => f.change === "conflicted");
  return (
    <div className="merge-bar">
      <p>
        <strong>{t.merging}</strong> {conflicted ? t.mergingConflicts : t.mergingReady}
      </p>
      <button disabled={busy} onClick={() => setAborting(true)}>
        {t.abortMerge}
      </button>
      <button
        className="primary"
        disabled={busy || conflicted}
        onClick={() => run("merge", () => gitFinishMerge(project))}
      >
        {t.finishMerge}
      </button>
      {aborting && (
        <ConfirmDialog
          title={t.abortTitle}
          hint={t.abortHint}
          confirm={t.confirmAbort}
          t={t}
          onConfirm={() => run("merge", () => gitAbortMerge(project))}
          onClose={() => setAborting(false)}
        />
      )}
    </div>
  );
}
