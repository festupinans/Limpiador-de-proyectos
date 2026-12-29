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
import { ErrorText } from "./ErrorText";
import { History } from "./History";
import { texts } from "./i18n";
import { formatSize, totals } from "./size";

interface Props {
  project: Project;
  git: Loadable<GitStatus> | undefined;
  measurement: Loadable<Folder[]> | undefined;
  language: Language;
  onMeasure: () => void;
  onRefreshGit: () => Promise<void>;
  onRemove: () => void;
}

const TABS = ["changes", "history", "cleanup"] as const;

export function ProjectDetail(props: Props) {
  const { project, git, measurement, language, onMeasure, onRefreshGit, onRemove } = props;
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
              <Folders measurement={measurement} language={language} />
              <p className="notice">{t.onlyMeasures}</p>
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

function Folders({ measurement, language }: Pick<Props, "measurement" | "language">) {
  const t = texts[language];
  if (!measurement || measurement.status === "loading") return <p>{t.measuring}</p>;
  if (measurement.status === "error") {
    return (
      <p>
        <ErrorText error={measurement.error} t={t} />{" "}
        {measurement.error.code === "notFound" && t.missingHint}
      </p>
    );
  }
  const folders = measurement.value;
  if (folders.length === 0) return <p>{t.nothing}</p>;

  const { auto, review } = totals(folders);
  return (
    <>
      <dl className="summary">
        <div>
          <dt>{t.selectionName.auto}</dt>
          <dd>{formatSize(auto, language)}</dd>
        </div>
        <div>
          <dt>{t.selectionName.review}</dt>
          <dd>{formatSize(review, language)}</dd>
        </div>
      </dl>
      <table>
        <thead>
          <tr>
            <th>{t.folder}</th>
            <th className="number">{t.size}</th>
            <th>{t.selection}</th>
            <th>{t.recovery}</th>
          </tr>
        </thead>
        <tbody>
          {folders.map((folder) => (
            <tr key={folder.path}>
              <td title={folder.path}>{folder.relative}</td>
              <td className="number">{formatSize(folder.bytes, language)}</td>
              <td>
                <span className={`tag ${folder.selection}`}>
                  {t.selectionName[folder.selection]}
                </span>
              </td>
              <td>{t.recoveryText[folder.recovery]}</td>
            </tr>
          ))}
        </tbody>
      </table>
      {folders.some((f) => f.unreadable > 0) && <p>{t.unreadable}</p>}
    </>
  );
}
