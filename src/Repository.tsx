import { useState, type FormEvent } from "react";
import {
  gitCommit,
  gitConnect,
  gitDiscard,
  gitFetch,
  gitInit,
  gitMerge,
  gitPull,
  gitPullRequest,
  gitPush,
  gitResolve,
  gitSwitch,
  toError,
  type AppError,
  type GitStatus,
  type Language,
  type Loadable,
  type Project,
} from "./api";
import { BranchPicker } from "./BranchPicker";
import { Changes, type Draft } from "./Changes";
import { ErrorText } from "./ErrorText";
import { History } from "./History";
import { MergeBar } from "./MergeBar";
import { Icon } from "./Icon";
import { texts, type Texts } from "./i18n";

export type GitAction =
  | "fetch"
  | "push"
  | "pull"
  | "commit"
  | "switch"
  | "discard"
  | "merge"
  | "resolve"
  | "init"
  | "connect"
  | "pullRequest";
/** Ejecuta una acción y actualiza el estado. Devuelve si terminó bien. */
export type RunGit = (action: GitAction, work: () => Promise<void>) => Promise<boolean>;

interface Props {
  project: Project;
  git: Loadable<GitStatus> | undefined;
  language: Language;
  tab: "changes" | "history" | "cleanup";
  onRefresh: () => Promise<void>;
}

const EMPTY: Draft = { title: "", description: "", chosen: {} };

export function Repository({ project, git, language, tab, onRefresh }: Props) {
  const [draft, setDraft] = useState(EMPTY);
  const [busy, setBusy] = useState<GitAction | null>(null);
  const [error, setError] = useState<AppError | null>(null);
  const t = texts[language];

  const run: RunGit = async (action, work) => {
    setBusy(action);
    setError(null);
    try {
      await work();
      return true;
    } catch (e) {
      setError(toError(e));
      return false;
    } finally {
      // También tras un fallo: git pudo avanzar en parte, como al consultar.
      await onRefresh();
      setBusy(null);
    }
  };

  if (tab === "cleanup") return null;
  if (!git || git.status === "loading") return <p>{t.loading}</p>;
  const problem = error && (
    <p className="error" role="alert">
      <ErrorText error={error} t={t} />
      <span className="actions">
        {error.code === "gitConflicts" && (
          <button onClick={() => run("merge", () => gitPull(project.path, true))}>
            {t.resolveHere}
          </button>
        )}
        <button onClick={() => setError(null)}>{t.close}</button>
      </span>
    </p>
  );
  if (git.status === "error") {
    return git.error.code === "notARepository" ? (
      <>
        <p>
          <strong>{t.noGitTitle}.</strong> {t.noGitHint}
        </p>
        <p className="muted">{t.startGitHint}</p>
        <button
          className="start"
          disabled={busy !== null}
          onClick={() => run("init", () => gitInit(project.path))}
        >
          {t.startGit}
        </button>
        {problem}
      </>
    ) : (
      <p>
        <ErrorText error={git.error} t={t} />
      </p>
    );
  }
  return (
    <>
      <GitBar project={project} git={git.value} language={language} busy={busy} run={run} />
      {problem}
      {git.value.merging && (
        <MergeBar
          project={project.path}
          git={git.value}
          busy={busy !== null}
          t={t}
          run={run}
        />
      )}
      {tab === "changes" ? (
        <Changes
          project={project.path}
          git={git.value}
          draft={draft}
          busy={busy}
          t={t}
          onDraft={setDraft}
          onCommit={async (message, files) => {
            const done = await run("commit", () => gitCommit(project.path, message, files));
            if (done) setDraft(EMPTY);
          }}
          onResolve={(file, keep) =>
            run("resolve", () => gitResolve(project.path, file, keep))
          }
          onDiscard={(files) => run("discard", () => gitDiscard(project.path, files))}
        />
      ) : (
        <History project={project.path} git={git.value} language={language} />
      )}
    </>
  );
}

interface BarProps {
  project: Project;
  git: GitStatus;
  language: Language;
  busy: GitAction | null;
  run: RunGit;
}

function GitBar({ project, git, language, busy, run }: BarProps) {
  const t = texts[language];
  const { path } = project;
  // Windows y git escriben la misma ruta con barras distintas.
  const slashes = (p: string) => p.replaceAll("\\", "/").toLowerCase();
  const wider = slashes(git.root) !== slashes(path);
  const published = git.upstream !== null;

  return (
    <div className="git-bar">
      <div className="actions">
        <BranchPicker
          project={path}
          git={git}
          busy={busy !== null}
          t={t}
          onSwitch={(branch, to) => run("switch", () => gitSwitch(path, branch, to))}
          onMerge={(branch) => run("merge", () => gitMerge(path, branch))}
        />
        {git.hasRemote && (
          <>
            {git.branch && (
              <>
                <button
                  className={git.ahead > 0 ? "primary" : undefined}
                  onClick={() => run("push", () => gitPush(path))}
                  disabled={busy !== null || !git.hasCommits || (published && git.ahead === 0)}
                >
                  <Icon name="up" />
                  {published ? `${t.push} (${git.ahead})` : t.publish}
                </button>
                {published && (
                  <button
                    onClick={() => run("pull", () => gitPull(path))}
                    disabled={busy !== null || git.behind === 0}
                  >
                    <Icon name="down" />
                    {t.pull} ({git.behind})
                  </button>
                )}
              </>
            )}
            <button onClick={() => run("fetch", () => gitFetch(path))} disabled={busy !== null}>
              <Icon name="refresh" />
              {t.fetch}
            </button>
            {git.pullRequest && (
              <button
                disabled={busy !== null}
                onClick={() => run("pullRequest", () => gitPullRequest(path))}
              >
                {t.pullRequest}
              </button>
            )}
          </>
        )}
        {busy && <span role="status">{t.working[busy]}</span>}
      </div>
      {git.hasRemote && (
        <p className="muted">
          {git.lastFetch
            ? `${t.lastFetch} ${new Date(git.lastFetch).toLocaleString(language, {
                dateStyle: "medium",
                timeStyle: "short",
              })}`
            : t.neverFetched}
        </p>
      )}
      {!git.hasRemote && (
        <>
          <p className="warning">{t.noRemoteHint}</p>
          <Connect
            busy={busy !== null}
            t={t}
            onConnect={(url) => run("connect", () => gitConnect(path, url))}
          />
        </>
      )}
      {git.hasRemote && git.branch && !published && <p className="warning">{t.noUpstreamHint}</p>}
      {wider && (
        <p className="muted">
          {t.repositoryAt} {git.root}
        </p>
      )}
    </div>
  );
}

interface ConnectProps {
  busy: boolean;
  t: Texts;
  onConnect: (url: string) => void;
}

function Connect({ busy, t, onConnect }: ConnectProps) {
  const [url, setUrl] = useState("");
  const submit = (event: FormEvent) => {
    event.preventDefault();
    onConnect(url.trim());
  };
  return (
    <form className="actions connect" onSubmit={submit}>
      <input
        aria-label={t.connectUrl}
        placeholder={t.connectUrl}
        value={url}
        onChange={(e) => setUrl(e.target.value)}
      />
      <button disabled={busy || !url.trim()}>{t.connect}</button>
    </form>
  );
}
