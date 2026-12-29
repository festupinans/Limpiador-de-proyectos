import type { GitStatus, Loadable } from "./api";
import type { Texts } from "./i18n";

/** Una línea para la lista de proyectos: "2 sin commit · 1 sin subir". */
export function gitSummary(git: Loadable<GitStatus> | undefined, t: Texts): string {
  if (!git || git.status === "loading") return "…";
  if (git.status === "error") {
    return git.error.code === "notARepository" ? t.noGit : t.error[git.error.code];
  }
  const { fileCount, ahead, behind, hasRemote } = git.value;
  const parts = [
    fileCount > 0 && `${fileCount} ${t.toCommit}`,
    // Sin remoto no hay dónde subir: se avisa de eso en su lugar.
    !hasRemote ? t.noRemote : ahead > 0 && `${ahead} ${t.toPush}`,
    behind > 0 && `${behind} ${t.toPull}`,
  ].filter(Boolean);
  return parts.join(" · ") || t.upToDate;
}
