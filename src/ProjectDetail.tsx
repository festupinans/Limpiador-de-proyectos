import { useState } from "react";
import {
  gitFetch,
  toError,
  type AppError,
  type Folder,
  type GitStatus,
  type Language,
  type Loadable,
  type Project,
} from "./api";
import { Changes } from "./Changes";
import { CleanPanel } from "./CleanPanel";
import { CleanupLog } from "./CleanupLog";
import { ErrorText } from "./ErrorText";
import { History } from "./History";
import { texts } from "./i18n";

interface Props {
  project: Project;
  git: Loadable<GitStatus> | undefined;
  measurement: Loadable<Folder[]> | undefined;
  language: Language;
  onMeasure: () => void;
  onCleaned: (path: string) => void;
  onRefreshGit: () => Promise<void>;
  onRemove: () => void;
}

const TABS = ["changes", "history", "cleanup"] as const;

export function ProjectDetail(props: Props) {
  const { project, git, measurement, language, onMeasure, onCleaned, onRefreshGit, onRemove } = props;
  const [tab, setTab] = useState<(typeof TABS)[number]>("changes");
  const t = texts[language];
  return (
    <section>
      <header className="detail">
        <div>
          <h2>{project.name}</h2>
          <p className="path">{project.path}</p>
        </div>
        <button onClick={onRemove} title={t.removeHint}>
          {t.remove}
        </button>
      </header>
      {!project.exists && !measurement ? (
        <p>
          {t.missing}. {t.missingHint}
        </p>
      ) : (
        <>
          <nav>
            {TABS.map((name) => (
              <button key={name} aria-current={name === tab} onClick={() => setTab(name)}>
                {t.tabs[name]}
              </button>
            ))}
          </nav>
          {tab === "cleanup" ? (
            <>
              <button
                className="start"
                onClick={onMeasure}
                disabled={measurement?.status === "loading"}
              >
                {t.measureAgain}
              </button>
              <CleanPanel
                items={[{ project, measurement }]}
                language={language}
                onCleaned={onCleaned}
              />
              <CleanupLog project={project.path} measurement={measurement} language={language} />
            </>
          ) : (
            <Repository
              project={project}
              git={git}
              language={language}
              tab={tab}
              onRefreshGit={onRefreshGit}
            />
          )}
        </>
      )}
    </section>
  );
}

function Repository({
  project,
  git,
  language,
  tab,
  onRefreshGit,
}: Pick<Props, "project" | "git" | "language" | "onRefreshGit"> & { tab: "changes" | "history" }) {
  const t = texts[language];
  if (!git || git.status === "loading") return <p>{t.loading}</p>;
  if (git.status === "error") {
    return git.error.code === "notARepository" ? (
      <p>
        <strong>{t.noGitTitle}.</strong> {t.noGitHint}
      </p>
    ) : (
      <p>
        <ErrorText error={git.error} t={t} />
      </p>
    );
  }
  return (
    <>
      <GitBar project={project} git={git.value} language={language} onRefreshGit={onRefreshGit} />
      {tab === "changes" ? (
        <Changes project={project.path} git={git.value} t={t} />
      ) : (
        <History project={project.path} git={git.value} language={language} />
      )}
    </>
  );
}

function GitBar({
  project,
  git,
  language,
  onRefreshGit,
}: Pick<Props, "project" | "language" | "onRefreshGit"> & { git: GitStatus }) {
  const [fetching, setFetching] = useState(false);
  const [error, setError] = useState<AppError | null>(null);
  const t = texts[language];

  const fetchServer = async () => {
    setFetching(true);
    setError(null);
    try {
      await gitFetch(project.path);
      await onRefreshGit();
    } catch (e) {
      setError(toError(e));
    } finally {
      setFetching(false);
    }
  };

  // Windows y git escriben la misma ruta con barras distintas.
  const slashes = (path: string) => path.replaceAll("\\", "/").toLowerCase();
  const wider = slashes(git.root) !== slashes(project.path);

  return (
    <div className="git-bar">
      <p>
        {git.branch ? (
          <>
            {t.branch} <strong>{git.branch}</strong>
          </>
        ) : (
          <strong>{t.detached}</strong>
        )}
        {git.hasRemote && (
          <>
            {" · "}
            {git.ahead} {t.toPush}
            {git.upstream && ` · ${git.behind} ${t.toPull}`}
          </>
        )}
      </p>
      {git.hasRemote && (
        <p className="fetch">
          <span className="muted">
            {git.lastFetch
              ? `${t.lastFetch} ${new Date(git.lastFetch).toLocaleString(language, {
                  dateStyle: "medium",
                  timeStyle: "short",
                })}`
              : t.neverFetched}
          </span>
          <button onClick={fetchServer} disabled={fetching}>
            {fetching ? t.fetching : t.fetch}
          </button>
        </p>
      )}
      {!git.hasRemote && <p className="warning">{t.noRemoteHint}</p>}
      {git.hasRemote && git.branch && !git.upstream && <p className="warning">{t.noUpstreamHint}</p>}
      {wider && (
        <p className="muted">
          {t.repositoryAt} {git.root}
        </p>
      )}
      {error && (
        <p className="error" role="alert">
          <ErrorText error={error} t={t} />
        </p>
      )}
    </div>
  );
}
