import { useCallback, useEffect, useRef, useState } from "react";
import * as api from "./api";
import type { ErrorCode, Folder, Found, Language, Project } from "./api";
import { FoundDialog } from "./FoundDialog";
import { texts } from "./i18n";
import { ProjectDetail } from "./ProjectDetail";
import { formatSize, totals } from "./size";

export type Measurement =
  | { status: "loading" }
  | { status: "ready"; folders: Folder[] }
  | { status: "error"; code: ErrorCode };

export function App() {
  const [language, setLanguage] = useState<Language>("es");
  const [projects, setProjects] = useState<Project[] | null>(null);
  const [selected, setSelected] = useState<string | null>(null);
  const [measurements, setMeasurements] = useState<Record<string, Measurement>>({});
  const [found, setFound] = useState<Found[] | null>(null);
  const [searching, setSearching] = useState(false);
  const [error, setError] = useState<ErrorCode | null>(null);
  const requested = useRef(new Set<string>());
  const t = texts[language];

  const measure = useCallback(async (path: string) => {
    requested.current.add(path);
    setMeasurements((all) => ({ ...all, [path]: { status: "loading" } }));
    let result: Measurement;
    try {
      result = { status: "ready", folders: await api.measureProject(path) };
    } catch (e) {
      result = { status: "error", code: api.errorCode(e) };
    }
    setMeasurements((all) => ({ ...all, [path]: result }));
  }, []);

  /** Ejecuta una acción del usuario y muestra el error, si lo hay. */
  const run = async (action: () => Promise<void>) => {
    setError(null);
    try {
      await action();
    } catch (e) {
      setError(api.errorCode(e));
    }
  };

  useEffect(() => {
    api
      .loadState()
      .then((state) => {
        setLanguage(state.language);
        setProjects(state.projects);
      })
      .catch((e) => {
        setProjects([]);
        setError(api.errorCode(e));
      });
  }, []);

  useEffect(() => {
    document.documentElement.lang = language;
    document.title = t.title;
  }, [language, t]);

  // Mide cada proyecto una vez, al aparecer en la lista.
  useEffect(() => {
    for (const project of projects ?? []) {
      if (project.exists && !requested.current.has(project.path)) {
        void measure(project.path);
      }
    }
  }, [projects, measure]);

  const add = (paths: string[]) =>
    run(async () => {
      const known = new Set(projects?.map((p) => p.path));
      const state = await api.addProjects(paths);
      setProjects(state.projects);
      setFound(null);
      const added = state.projects.find((p) => !known.has(p.path));
      if (added) setSelected(added.path);
    });

  const pickAndAdd = () =>
    run(async () => {
      const path = await api.pickFolder(t.pickProject);
      if (path) await add([path]);
    });

  const pickAndSearch = () =>
    run(async () => {
      const root = await api.pickFolder(t.pickSearch);
      if (!root) return;
      setSearching(true);
      try {
        setFound(await api.discoverProjects(root));
      } finally {
        setSearching(false);
      }
    });

  const remove = (path: string) =>
    run(async () => {
      setProjects((await api.removeProject(path)).projects);
      requested.current.delete(path);
    });

  const changeLanguage = (next: Language) =>
    run(async () => {
      setLanguage(next);
      await api.setLanguage(next);
    });

  if (!projects) return null;

  const current = projects.find((p) => p.path === selected) ?? projects[0];
  const listed = projects.map((p) => measurements[p.path]);
  const total = totals(listed.flatMap((m) => (m?.status === "ready" ? m.folders : [])));
  const measuring = listed.some((m) => m?.status === "loading");

  const sizeLabel = (project: Project) => {
    const m = measurements[project.path];
    if (!project.exists) return t.missing;
    if (m?.status === "ready") {
      const { auto, review } = totals(m.folders);
      return formatSize(auto + review, language);
    }
    return m?.status === "error" ? t.error[m.code] : t.measuring;
  };

  return (
    <div className="app">
      <aside>
        <header>
          <h1>{t.projects}</h1>
          <select
            aria-label={t.language}
            value={language}
            onChange={(e) => changeLanguage(e.target.value as Language)}
          >
            <option value="es">Español</option>
            <option value="en">English</option>
          </select>
        </header>
        <ul className="projects">
          {projects.map((project) => (
            <li key={project.path}>
              <button
                className="project"
                aria-current={project === current}
                title={project.path}
                onClick={() => setSelected(project.path)}
              >
                <strong>{project.name}</strong>
                <span>
                  {t.kind[project.kind]} · {sizeLabel(project)}
                </span>
              </button>
            </li>
          ))}
        </ul>
        <footer>
          {projects.length > 0 && (
            <p className="total">
              {t.total}
              <strong>
                {formatSize(total.auto + total.review, language)}
                {measuring && "…"}
              </strong>
            </p>
          )}
          <button className="primary" onClick={pickAndAdd}>
            {t.addFolder}
          </button>
          <button onClick={pickAndSearch} disabled={searching}>
            {searching ? t.searching : t.search}
          </button>
        </footer>
      </aside>
      <main>
        {error && (
          <p className="error" role="alert">
            {t.error[error]}
            <button onClick={() => setError(null)}>{t.close}</button>
          </p>
        )}
        {current ? (
          <ProjectDetail
            project={current}
            measurement={measurements[current.path]}
            language={language}
            onMeasure={() => measure(current.path)}
            onRemove={() => remove(current.path)}
          />
        ) : (
          <div className="empty">
            <h2>{t.noProjects}</h2>
            <p>{t.noProjectsHint}</p>
          </div>
        )}
        <p className="notice">{t.onlyMeasures}</p>
      </main>
      {found && (
        <FoundDialog
          found={found}
          added={new Set(projects.map((p) => p.path))}
          t={t}
          onAdd={add}
          onClose={() => setFound(null)}
        />
      )}
    </div>
  );
}
