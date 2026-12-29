import type { Language, Project } from "./api";
import type { Measurement } from "./App";
import { texts } from "./i18n";
import { formatSize, totals } from "./size";

interface Props {
  project: Project;
  measurement: Measurement | undefined;
  language: Language;
  onMeasure: () => void;
  onRemove: () => void;
}

export function ProjectDetail({ project, measurement, language, onMeasure, onRemove }: Props) {
  const t = texts[language];
  return (
    <section>
      <header className="detail">
        <div>
          <h2>{project.name}</h2>
          <p className="path">{project.path}</p>
        </div>
        <button onClick={onMeasure} disabled={measurement?.status === "loading"}>
          {t.measureAgain}
        </button>
        <button onClick={onRemove} title={t.removeHint}>
          {t.remove}
        </button>
      </header>
      {!project.exists && !measurement ? (
        <p>
          {t.missing}. {t.missingHint}
        </p>
      ) : (
        <Folders measurement={measurement} language={language} />
      )}
    </section>
  );
}

function Folders({ measurement, language }: Pick<Props, "measurement" | "language">) {
  const t = texts[language];
  if (!measurement || measurement.status === "loading") return <p>{t.measuring}</p>;
  if (measurement.status === "error") {
    return (
      <p>
        {t.error[measurement.code]} {measurement.code === "notFound" && t.missingHint}
      </p>
    );
  }
  const { folders } = measurement;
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
