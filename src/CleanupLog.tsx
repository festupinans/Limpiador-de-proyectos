import { useEffect, useState } from "react";
import { cleanupLog, type Folder, type Language, type Loadable, type LogEntry } from "./api";
import { texts } from "./i18n";
import { formatSize } from "./size";

interface Props {
  project: string;
  /** Al medir de nuevo después de borrar, el registro se vuelve a leer. */
  measurement: Loadable<Folder[]> | undefined;
  language: Language;
}

export function CleanupLog({ project, measurement, language }: Props) {
  const [entries, setEntries] = useState<LogEntry[]>([]);
  const t = texts[language];

  useEffect(() => {
    let current = true;
    cleanupLog(project)
      .then((log) => current && setEntries(log))
      .catch(() => {});
    return () => {
      current = false;
    };
  }, [project, measurement]);

  if (entries.length === 0) return null;
  return (
    <details>
      <summary>
        {t.log} ({entries.length})
      </summary>
      <ul>
        {entries.map((e) => (
          <li key={`${e.date} ${e.folder}`} className="row">
            <span>
              {e.folder}
              <span className="muted">
                {" · "}
                {new Date(e.date).toLocaleString(language, {
                  dateStyle: "medium",
                  timeStyle: "short",
                })}
                {" · "}
                {e.permanent ? t.deleted : t.inTrash}
              </span>
            </span>
            <span className="number">{formatSize(e.bytes, language)}</span>
          </li>
        ))}
      </ul>
    </details>
  );
}
