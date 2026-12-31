import { useEffect, useRef, useState } from "react";
import {
  CACHES,
  cleanCaches,
  cleanFolders,
  toError,
  type AppError,
  type Cleaned,
  type Folder,
  type Language,
  type Project,
} from "./api";
import { Reason } from "./CleanPanel";
import { ErrorText } from "./ErrorText";
import { texts } from "./i18n";
import { formatSize, sum } from "./size";

export interface CleanRequest {
  project: Project;
  folders: Folder[];
}

interface Result {
  project: Project;
  cleaned: Cleaned[];
  error?: AppError;
}

interface Props {
  request: CleanRequest[];
  /** Opción elegida en Ajustes. */
  startPermanent: boolean;
  language: Language;
  onCleaned: (path: string) => void;
  onClose: () => void;
}

/** Confirma la lista final, borra y muestra qué pasó con cada carpeta. */
export function CleanDialog({ request, startPermanent, language, onCleaned, onClose }: Props) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [permanent, setPermanent] = useState(startPermanent);
  const [current, setCurrent] = useState<string | null>(null);
  const [results, setResults] = useState<Result[] | null>(null);
  const t = texts[language];

  useEffect(() => {
    if (!dialog.current?.open) dialog.current?.showModal();
  }, []);

  const clean = async () => {
    const done: Result[] = [];
    for (const { project, folders } of request) {
      setCurrent(project.name);
      try {
        const paths = folders.map((f) => f.path);
        const cleaned =
          project.path === CACHES
            ? await cleanCaches(paths, permanent)
            : await cleanFolders(project.path, paths, permanent);
        done.push({ project, cleaned });
      } catch (e) {
        done.push({ project, cleaned: [], error: toError(e) });
      }
      onCleaned(project.path);
    }
    setCurrent(null);
    setResults(done);
  };

  const bytes = sum(request.flatMap((r) => r.folders));
  return (
    <dialog
      ref={dialog}
      aria-labelledby="clean-title"
      onCancel={(e) => current && e.preventDefault()}
      onClose={onClose}
    >
      {results ? (
        <Results results={results} permanent={permanent} language={language} />
      ) : (
        <>
          <h2 id="clean-title">{t.confirmTitle}</h2>
          <ul>
            {request.map(({ project, folders }) => (
              <li key={project.path}>
                <strong>{project.name}</strong>
                <ul>
                  {folders.map((f) => (
                    <li key={f.path} className="row">
                      <span className="path">{f.path}</span>
                      <span className="number">{formatSize(f.bytes, language)}</span>
                    </li>
                  ))}
                </ul>
              </li>
            ))}
          </ul>
          <fieldset disabled={current !== null}>
            <label>
              <input type="radio" checked={!permanent} onChange={() => setPermanent(false)} />
              <span>
                {t.toTrash}
                <span className="muted block">{t.toTrashHint}</span>
              </span>
            </label>
            <label>
              <input type="radio" checked={permanent} onChange={() => setPermanent(true)} />
              <span>
                {t.permanently}
                <span className="muted block">{t.permanentlyHint}</span>
              </span>
            </label>
          </fieldset>
        </>
      )}
      <footer>
        {current && (
          <span role="status">
            {t.cleaning} {current}…
          </span>
        )}
        <button disabled={current !== null} onClick={() => dialog.current?.close()}>
          {results ? t.close : t.cancel}
        </button>
        {!results && (
          <button
            className={permanent ? "danger" : "primary"}
            disabled={current !== null}
            onClick={clean}
          >
            {permanent ? t.confirmDelete : t.confirmTrash} ({formatSize(bytes, language)})
          </button>
        )}
      </footer>
    </dialog>
  );
}

function Results({
  results,
  permanent,
  language,
}: {
  results: Result[];
  permanent: boolean;
  language: Language;
}) {
  const t = texts[language];
  const removed = results
    .flatMap((r) => r.cleaned)
    .reduce((total, c) => total + (c.status === "removed" ? c.bytes : 0), 0);
  return (
    <>
      <h2 id="clean-title">
        {formatSize(removed, language)} {permanent ? t.freed : t.trashed}
      </h2>
      {!permanent && removed > 0 && <p className="warning">{t.emptyTrash}</p>}
      <ul>
        {results.map(({ project, cleaned, error }) => (
          <li key={project.path}>
            <strong>{project.name}</strong>
            {error && <ErrorText error={error} t={t} />}
            <ul>
              {cleaned.map((c) => (
                <li key={c.path} className="row">
                  <span>{c.relative}</span>
                  <span className={c.status}>
                    {c.status === "removed" && (permanent ? t.deleted : t.inTrash)}
                    {c.status === "blocked" && <Reason reason={c.blocker} names={t.blocker} />}
                    {c.status === "failed" && (
                      <>
                        {permanent ? t.deleteFailed : t.trashFailed} <code>{c.detail}</code>
                      </>
                    )}
                  </span>
                </li>
              ))}
            </ul>
          </li>
        ))}
      </ul>
    </>
  );
}
