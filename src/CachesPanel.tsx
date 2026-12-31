import { useCallback, useEffect, useState } from "react";
import { CACHES, load, measureCaches, type Folder, type Language, type Loadable } from "./api";
import { CleanPanel } from "./CleanPanel";
import { CleanupLog } from "./CleanupLog";
import { Icon } from "./Icon";
import { texts } from "./i18n";

interface Props {
  language: Language;
  permanent: boolean;
}

/** Carpetas que comparten todos los proyectos, como la caché de npm. */
export function CachesPanel({ language, permanent }: Props) {
  const [measurement, setMeasurement] = useState<Loadable<Folder[]>>({ status: "loading" });
  const t = texts[language];

  const measure = useCallback(async () => {
    setMeasurement({ status: "loading" });
    setMeasurement(await load(measureCaches()));
  }, []);
  useEffect(() => void measure(), [measure]);

  // La limpieza las trata como un proyecto más.
  const project = { path: CACHES, name: t.cachesTitle, kind: "web", exists: true } as const;
  const none = measurement.status === "ready" && measurement.value.length === 0;
  return (
    <section>
      <h2>{t.cachesTitle}</h2>
      <p className="muted">{t.cachesHint}</p>
      <button className="start" onClick={measure} disabled={measurement.status === "loading"}>
        <Icon name="refresh" />
        {t.measureAgain}
      </button>
      {none ? (
        <p>{t.noCaches}</p>
      ) : (
        <CleanPanel
          items={[{ project, measurement }]}
          language={language}
          permanent={permanent}
          onCleaned={measure}
        />
      )}
      <CleanupLog project={CACHES} measurement={measurement} language={language} />
    </section>
  );
}
