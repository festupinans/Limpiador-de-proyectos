import { useEffect, useState, type FormEvent } from "react";
import { gitBranches, type Branches, type GitStatus, type SwitchTo } from "./api";
import { Icon } from "./Icon";
import type { Texts } from "./i18n";

interface Props {
  project: string;
  git: GitStatus;
  busy: boolean;
  t: Texts;
  onMerge: (branch: string) => void;
  onSwitch: (branch: string, to: SwitchTo) => Promise<boolean>;
}

/** Muestra la rama actual, cambia a otra o crea una nueva. */
export function BranchPicker({ project, git, busy, t, onMerge, onSwitch }: Props) {
  const [branches, setBranches] = useState<Branches>({ local: [], remote: [] });
  const [name, setName] = useState<string | null>(null);

  // Depende de `git`: consultar el servidor puede traer ramas nuevas.
  useEffect(() => {
    let current = true;
    gitBranches(project)
      .then((list) => current && setBranches(list))
      .catch(() => {});
    return () => {
      current = false;
    };
  }, [project, git]);

  if (name !== null) {
    const create = async (event: FormEvent) => {
      event.preventDefault();
      if (await onSwitch(name.trim(), "new")) setName(null);
    };
    return (
      <form className="actions" onSubmit={create}>
        <input
          autoFocus
          aria-label={t.newBranchName}
          placeholder={t.newBranchName}
          value={name}
          onChange={(e) => setName(e.target.value)}
        />
        <button className="primary" disabled={busy || !name.trim()}>
          {t.create}
        </button>
        <button type="button" onClick={() => setName(null)}>
          {t.cancel}
        </button>
      </form>
    );
  }

  const option = (to: SwitchTo) => (branch: string) => (
    <option key={branch} value={`${to}:${branch}`}>
      {branch}
    </option>
  );
  const choose = (value: string) => {
    const split = value.indexOf(":");
    const to = value.slice(0, split) as SwitchTo;
    if (to === "new") setName("");
    else void onSwitch(value.slice(split + 1), to);
  };
  const others = branches.local.filter((b) => b !== git.branch);
  const canMerge = git.branch && git.hasCommits && !git.merging;
  const mergeable = canMerge ? [...others, ...branches.remote] : [];
  return (
    <>
      <label className="actions">
        <Icon name="branch" />
        {t.branch}
        <select
          value={`local:${git.branch ?? ""}`}
          disabled={busy}
          onChange={(e) => choose(e.target.value)}
        >
          <option value={`local:${git.branch ?? ""}`}>{git.branch ?? t.detached}</option>
          {others.length > 0 && (
            <optgroup label={t.onThisComputer}>{others.map(option("local"))}</optgroup>
          )}
          {branches.remote.length > 0 && (
            <optgroup label={t.onServer}>{branches.remote.map(option("remote"))}</optgroup>
          )}
          <option value="new:">{t.newBranch}</option>
        </select>
      </label>
      {mergeable.length > 0 && (
        <select
          aria-label={t.mergeInto}
          value=""
          disabled={busy}
          onChange={(e) => onMerge(e.target.value)}
        >
          <option value="">{t.mergeBranch}</option>
          {mergeable.map((branch) => (
            <option key={branch} value={branch}>
              {branch}
            </option>
          ))}
        </select>
      )}
    </>
  );
}
