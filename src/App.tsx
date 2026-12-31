import { useCallback, useEffect, useRef, useState } from "react";
import * as api from "./api";
import type {
  Account,
  AppError,
  AutoClean,
  Folder,
  Found,
  GitStatus,
  Language,
  Loadable,
  Project,
  Rule,
  Sort,
  Theme,
} from "./api";
import { CachesPanel } from "./CachesPanel";
import { CleanPanel } from "./CleanPanel";
import { CloneDialog } from "./CloneDialog";
import { ErrorText } from "./ErrorText";
import { FoundDialog } from "./FoundDialog";
import { gitSummary } from "./gitSummary";
import { Icon } from "./Icon";
import { texts } from "./i18n";
import { ProjectDetail } from "./ProjectDetail";
import { filterProjects, sortProjects } from "./projectList";
import { SettingsDialog } from "./SettingsDialog";
import { formatSize, sum } from "./size";
import { SpaceBar } from "./SpaceBar";
import { unusedProjects } from "./unused";

/** Lo que ocupa el panel principal. */
type View = "project" | "many" | "unused" | "caches";

export function App() {
  const [language, setLanguage] = useState<Language>("es");
  const [theme, setTheme] = useState<Theme>("system");
  const [sort, setSort] = useState<Sort>("name");
  const [permanent, setPermanent] = useState(false);
  const [filter, setFilter] = useState("");
  const [activity, setActivity] = useState<Record<string, number | null>>({});
  const [account, setAccount] = useState<Account | null>(null);
  const [canLogIn, setCanLogIn] = useState(false);
  const [settings, setSettings] = useState(false);
  const [projects, setProjects] = useState<Project[] | null>(null);
  const [selected, setSelected] = useState<string | null>(null);
  const [measurements, setMeasurements] = useState<Record<string, Loadable<Folder[]>>>({});
  const [statuses, setStatuses] = useState<Record<string, Loadable<GitStatus>>>({});
  const [view, setView] = useState<View>("project");
  const [asking, setAsking] = useState(false);
  const [cloning, setCloning] = useState(false);
  const [autoCleaned, setAutoCleaned] = useState(0);
  const [newVersion, setNewVersion] = useState<string | null>(null);
  const [autoClean, setAutoClean] = useState<AutoClean>("never");
  const [found, setFound] = useState<Found[] | null>(null);
  const [searching, setSearching] = useState(false);
  const [error, setError] = useState<AppError | null>(null);
  const requested = useRef(new Set<string>());
  const t = texts[language];

  const measure = useCallback(async (path: string) => {
    requested.current.add(path);
    setMeasurements((all) => ({ ...all, [path]: { status: "loading" } }));
    const result = await api.load(api.measureProject(path));
    setMeasurements((all) => ({ ...all, [path]: result }));
  }, []);

  /** Actualiza el estado de git sin ocultar el anterior mientras llega. */
  const refreshGit = useCallback(async (path: string) => {
    const result = await api.load(api.gitStatus(path));
    setStatuses((all) => ({ ...all, [path]: result }));
  }, []);

  const readActivity = useCallback(async (path: string) => {
    const result = await api.load(api.lastActivity(path));
    if (result.status === "ready") setActivity((all) => ({ ...all, [path]: result.value }));
  }, []);

  /** Ejecuta una acción del usuario y muestra el error, si lo hay. */
  const run = async (action: () => Promise<void>) => {
    setError(null);
    try {
      await action();
    } catch (e) {
      setError(api.toError(e));
    }
  };

  useEffect(() => {
    api
      .loadState()
      .then((state) => {
        setLanguage(state.language);
        setTheme(state.theme);
        setSort(state.sort);
        setPermanent(state.permanent);
        setAutoClean(state.autoClean);
        setAccount(state.account);
        setCanLogIn(state.canLogIn);
        setProjects(state.projects);
      })
      .catch((e) => {
        setProjects([]);
        setError(api.toError(e));
      });
  }, []);

  useEffect(() => {
    api.newVersion().then(setNewVersion).catch(() => {});
  }, []);

  useEffect(() => {
    document.documentElement.lang = language;
    document.title = t.title;
  }, [language, t]);

  useEffect(() => {
    document.documentElement.style.colorScheme = theme === "system" ? "light dark" : theme;
  }, [theme]);

  // Lee cada proyecto una vez, al aparecer en la lista.
  useEffect(() => {
    for (const project of projects ?? []) {
      if (project.exists && !requested.current.has(project.path)) {
        void measure(project.path);
        void refreshGit(project.path);
        void readActivity(project.path);
      }
    }
  }, [projects, measure, refreshGit, readActivity]);

  // Al volver a la ventana, git pudo cambiar desde otro programa.
  useEffect(() => {
    const refresh = () => {
      for (const project of projects ?? []) {
        if (project.exists) void refreshGit(project.path);
      }
    };
    window.addEventListener("focus", refresh);
    return () => window.removeEventListener("focus", refresh);
  }, [projects, refreshGit]);

  // La limpieza automática corre aparte: puede terminar antes de abrir la ventana.
  useEffect(() => {
    const show = async () => {
      const bytes = await api.autoCleaned();
      if (bytes === 0) return;
      setAutoCleaned((before) => before + bytes);
      for (const path of requested.current) void measure(path);
    };
    const listening = api.onAutoCleaned(() => void show());
    void show();
    return () => void listening.then((stop) => stop());
  }, [measure]);

  const select = (path: string) => {
    setSelected(path);
    setView("project");
  };

  const afterClean = (path: string) => {
    void measure(path);
    void refreshGit(path);
  };

  const add = (paths: string[]) =>
    run(async () => {
      const known = new Set(projects?.map((p) => p.path));
      const state = await api.addProjects(paths);
      setProjects(state.projects);
      setFound(null);
      const added = state.projects.find((p) => !known.has(p.path));
      if (added) select(added.path);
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

  const clone = (url: string) =>
    run(async () => {
      const parent = await api.pickFolder(t.cloneTitle);
      if (!parent) return;
      setCloning(true);
      try {
        const path = await api.gitClone(url, parent);
        const inside = await api.discoverProjects(path);
        // Un repositorio puede tener el proyecto en una carpeta, o varios.
        const only = inside.length === 1 ? inside[0] : inside.find((p) => p.path === path);
        if (only) await add([only.path]);
        else setFound(inside);
      } finally {
        setCloning(false);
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

  const changeTheme = (next: Theme) =>
    run(async () => {
      setTheme(next);
      await api.setTheme(next);
    });

  const changeSort = (next: Sort) =>
    run(async () => {
      setSort(next);
      await api.setSort(next);
    });

  const changePermanent = (next: boolean) =>
    run(async () => {
      setPermanent(next);
      await api.setPermanent(next);
    });

  const changeAutoClean = (next: AutoClean) =>
    run(async () => {
      setAutoClean(next);
      await api.setAutoClean(next);
    });

  const changeRule = (path: string, folder: Folder, rule: Rule | null) =>
    run(async () => {
      await api.setRule(path, folder.relative, rule);
      // El tamaño no cambia: no hace falta medir de nuevo.
      setMeasurements((all) => {
        const m = all[path];
        if (m?.status !== "ready") return all;
        const value = m.value.map((f) => (f.path === folder.path ? { ...f, rule } : f));
        return { ...all, [path]: { status: "ready", value } };
      });
    });

  if (!projects) return null;

  const current = projects.find((p) => p.path === selected) ?? projects[0];
  const listed = projects.map((p) => measurements[p.path]);
  const total = sum(listed.flatMap((m) => (m?.status === "ready" ? m.value : [])));
  const measuring = listed.some((m) => m?.status === "loading");

  const unused = unusedProjects(projects, measurements, activity);
  const listedFor = view === "unused" ? unused : projects;
  const visible = sortProjects(filterProjects(projects, filter), sort, measurements, activity);

  const sizeLabel = (project: Project) => {
    const m = measurements[project.path];
    if (!project.exists) return t.missing;
    if (m?.status === "ready") return formatSize(sum(m.value), language);
    return m?.status === "error" ? t.error[m.error.code] : t.measuring;
  };

  return (
    <div className="app">
      <aside>
        <header>
          <h1>{t.title}</h1>
          <button className="quiet" aria-label={t.settings} title={t.settings} onClick={() => setSettings(true)}>
            <Icon name="settings" />
          </button>
        </header>
        {projects.length > 0 && (
          <div className="total">
            <span className="muted">{t.total}</span>
            <strong>
              {formatSize(total, language)}
              {measuring && "…"}
            </strong>
            <SpaceBar projects={projects} measurements={measurements} />
            <div className="pair">
              {projects.length > 1 && (
                <button aria-current={view === "many"} onClick={() => setView("many")}>
                  {t.cleanMany}
                </button>
              )}
              {(unused.length > 0 || view === "unused") && (
                <button
                  aria-current={view === "unused"}
                  title={t.unusedHint}
                  onClick={() => setView("unused")}
                >
                  {unused.length} {t.unused}
                </button>
              )}
              <button aria-current={view === "caches"} onClick={() => setView("caches")}>
                {t.caches}
              </button>
            </div>
          </div>
        )}
        {projects.length > 1 && (
          <div className="list-tools">
            <input
              type="search"
              aria-label={t.filter}
              placeholder={t.filter}
              value={filter}
              onChange={(e) => setFilter(e.target.value)}
            />
            <label>
              {t.sortBy}
              <select value={sort} onChange={(e) => changeSort(e.target.value as Sort)}>
                {(["name", "size", "activity"] as const).map((name) => (
                  <option key={name} value={name}>
                    {t.sortName[name]}
                  </option>
                ))}
              </select>
            </label>
          </div>
        )}
        <ul className="projects">
          {visible.length === 0 && projects.length > 0 && <li className="muted">{t.noMatches}</li>}
          {visible.map((project) => (
            <li key={project.path}>
              <button
                className="project"
                aria-current={project === current && view === "project"}
                title={project.path}
                onClick={() => select(project.path)}
              >
                <span className={`badge ${project.kind}`}>
                  <Icon name={project.kind} />
                </span>
                <span className="summary">
                  <strong>{project.name}</strong>
                  <span>
                    {t.kind[project.kind]} · {sizeLabel(project)}
                  </span>
                  {sort === "activity" && activity[project.path] && (
                    <span>
                      {t.lastActivity}{" "}
                      {new Date(activity[project.path]!).toLocaleDateString(language, {
                        dateStyle: "medium",
                      })}
                    </span>
                  )}
                  {project.exists && <span>{gitSummary(statuses[project.path], t)}</span>}
                </span>
              </button>
            </li>
          ))}
        </ul>
        <footer>
          <button className={projects.length === 0 ? "primary" : undefined} onClick={pickAndAdd}>
            <Icon name="plus" />
            {t.addFolder}
          </button>
          <div className="pair">
            <button onClick={pickAndSearch} disabled={searching}>
              <Icon name="search" />
              {searching ? t.searching : t.search}
            </button>
            <button onClick={() => setAsking(true)} disabled={cloning}>
              <Icon name="down" />
              {cloning ? t.cloning : t.clone}
            </button>
          </div>
        </footer>
      </aside>
      <main>
        {error && (
          <p className="error" role="alert">
            <ErrorText error={error} t={t} />
            <button onClick={() => setError(null)}>{t.close}</button>
          </p>
        )}
        {newVersion && (
          <p className="notice" role="status">
            {t.newVersion} {newVersion}
            <span className="actions">
              <button className="primary" onClick={() => run(api.openDownloads)}>
                {t.download}
              </button>
              <button onClick={() => setNewVersion(null)}>{t.close}</button>
            </span>
          </p>
        )}
        {autoCleaned > 0 && (
          <p className="notice" role="status">
            {t.autoCleaned} {formatSize(autoCleaned, language)}.
            <button onClick={() => setAutoCleaned(0)}>{t.close}</button>
          </p>
        )}
        {view === "caches" ? (
          <CachesPanel language={language} permanent={permanent} />
        ) : view !== "project" && projects.length > 0 ? (
          <section>
            <h2>{t.cleanMany}</h2>
            <p className="muted">
              {view === "unused" && `${t.unusedHint} `}
              {t.cleanManyHint}
            </p>
            <CleanPanel
              key={view}
              showNames
              items={listedFor
                .filter((p) => p.exists)
                .map((project) => ({ project, measurement: measurements[project.path] }))}
              language={language}
              permanent={permanent}
              onRule={changeRule}
              onCleaned={afterClean}
            />
          </section>
        ) : current ? (
          <ProjectDetail
            key={current.path}
            project={current}
            git={statuses[current.path]}
            measurement={measurements[current.path]}
            language={language}
            permanent={permanent}
            onRule={changeRule}
            onMeasure={() => measure(current.path)}
            onCleaned={afterClean}
            onRefreshGit={() => refreshGit(current.path)}
            onRemove={() => remove(current.path)}
          />
        ) : (
          <div className="empty">
            <p className="kinds">
              {(["unity", "unreal", "web"] as const).map((kind) => (
                <span key={kind} className={`badge ${kind}`}>
                  <Icon name={kind} />
                </span>
              ))}
            </p>
            <h2>{t.noProjects}</h2>
            <p>{t.noProjectsHint}</p>
          </div>
        )}
      </main>
      {settings && (
        <SettingsDialog
          language={language}
          theme={theme}
          permanent={permanent}
          autoClean={autoClean}
          account={account}
          canLogIn={canLogIn}
          t={t}
          onLanguage={changeLanguage}
          onTheme={changeTheme}
          onPermanent={changePermanent}
          onAutoClean={changeAutoClean}
          onAccount={setAccount}
          onClose={() => setSettings(false)}
        />
      )}
      {asking && <CloneDialog t={t} onClone={clone} onClose={() => setAsking(false)} />}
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
