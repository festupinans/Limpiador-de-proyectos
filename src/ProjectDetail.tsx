import { useState } from "react";
import type { Folder, GitStatus, Language, Loadable, Project, Rule } from "./api";
import { CleanPanel } from "./CleanPanel";
import { CleanupLog } from "./CleanupLog";
import { Icon } from "./Icon";
import { texts } from "./i18n";
import { Repository } from "./Repository";

interface Props {
  project: Project;
  git: Loadable<GitStatus> | undefined;
  measurement: Loadable<Folder[]> | undefined;
  language: Language;
  permanent: boolean;
  onMeasure: () => void;
  onRule: (project: string, folder: Folder, rule: Rule | null) => void;
  onCleaned: (path: string) => void;
  onRefreshGit: () => Promise<void>;
  onRemove: () => void;
}

const TABS = ["changes", "history", "cleanup"] as const;

export function ProjectDetail(props: Props) {
  const { project, git, measurement, language, permanent } = props;
  const { onMeasure, onRule, onCleaned, onRefreshGit, onRemove } = props;
  const [tab, setTab] = useState<(typeof TABS)[number]>("changes");
  const t = texts[language];
  return (
    <section>
      <header className="detail">
        <span className={`badge ${project.kind}`}>
          <Icon name={project.kind} />
        </span>
        <div>
          <h2>{project.name}</h2>
          <p className="path">{project.path}</p>
        </div>
        <button className="quiet" onClick={onRemove} title={t.removeHint}>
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
          {tab === "cleanup" && (
            <>
              <button
                className="start"
                onClick={onMeasure}
                disabled={measurement?.status === "loading"}
              >
                <Icon name="refresh" />
                {t.measureAgain}
              </button>
              <CleanPanel
                items={[{ project, measurement }]}
                language={language}
                permanent={permanent}
                onRule={onRule}
                onCleaned={onCleaned}
              />
              <CleanupLog project={project.path} measurement={measurement} language={language} />
            </>
          )}
          {/* Sigue montado en Limpieza para conservar el mensaje del commit. */}
          <Repository
            project={project}
            git={git}
            language={language}
            tab={tab}
            onRefresh={onRefreshGit}
          />
        </>
      )}
    </section>
  );
}
