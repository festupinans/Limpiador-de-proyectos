import { useState } from "react";
import type { Folder, Language, Loadable, Project, Rule } from "./api";
import { CleanDialog, type CleanRequest } from "./CleanDialog";
import { ErrorText } from "./ErrorText";
import { Icon } from "./Icon";
import { texts } from "./i18n";
import { formatSize, isCleanable, sum } from "./size";

export interface CleanItem {
  project: Project;
  measurement: Loadable<Folder[]> | undefined;
}

interface Props {
  items: CleanItem[];
  language: Language;
  /** Muestra el nombre de cada proyecto; sobra cuando solo hay uno. */
  showNames?: boolean;
  permanent: boolean;
  /** Sin esto no se ofrecen reglas: las cachés no las tienen. */
  onRule?: (project: string, folder: Folder, rule: Rule | null) => void;
  onCleaned: (path: string) => void;
}

/** Lista de carpetas con casillas y el botón para revisar y borrar. */
export function CleanPanel(props: Props) {
  const { items, language, showNames, permanent, onRule, onCleaned } = props;
  // Solo guarda lo que el usuario cambió: el resto sigue la selección propuesta.
  const [changed, setChanged] = useState<Readonly<Record<string, boolean>>>({});
  const [request, setRequest] = useState<CleanRequest[] | null>(null);
  const t = texts[language];

  const isChosen = (f: Folder) =>
    isCleanable(f) && (changed[f.path] ?? (f.rule === "always" || f.selection === "auto"));
  const chosen = items
    .map(({ project, measurement }) => ({
      project,
      folders: measurement?.status === "ready" ? measurement.value.filter(isChosen) : [],
    }))
    .filter(({ folders }) => folders.length > 0);
  const bytes = sum(chosen.flatMap(({ folders }) => folders));

  return (
    <>
      {items.map(({ project, measurement }) => (
        <div key={project.path} className="clean-item">
          {showNames && (
            <h3>
              <span className={`badge ${project.kind}`}>
                <Icon name={project.kind} />
              </span>
              {project.name}
            </h3>
          )}
          <Folders
            measurement={measurement}
            language={language}
            isChosen={isChosen}
            onToggle={(f) => setChanged({ ...changed, [f.path]: !isChosen(f) })}
            onRule={
              onRule &&
              ((f, rule) => {
                // La regla nueva manda sobre lo que se marcó antes a mano.
                const { [f.path]: _, ...rest } = changed;
                setChanged(rest);
                onRule(project.path, f, rule);
              })
            }
          />
        </div>
      ))}
      <div className="clean-bar">
        <strong>
          {formatSize(bytes, language)} {t.selected}
        </strong>
        <button
          className="primary"
          disabled={chosen.length === 0}
          onClick={() => setRequest(chosen)}
        >
          {t.review}
        </button>
      </div>
      {request && (
        <CleanDialog
          request={request}
          startPermanent={permanent}
          language={language}
          onCleaned={onCleaned}
          onClose={() => {
            setRequest(null);
            setChanged({});
          }}
        />
      )}
    </>
  );
}

interface FoldersProps {
  measurement: Loadable<Folder[]> | undefined;
  language: Language;
  isChosen: (folder: Folder) => boolean;
  onToggle: (folder: Folder) => void;
  onRule?: (folder: Folder, rule: Rule | null) => void;
}

function Folders({ measurement, language, isChosen, onToggle, onRule }: FoldersProps) {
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
  const largest = Math.max(...folders.map((f) => f.bytes));
  if (folders.length === 0) return <p>{t.nothing}</p>;
  return (
    <>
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
              <td title={folder.path}>
                <label>
                  <input
                    type="checkbox"
                    checked={isChosen(folder)}
                    disabled={!isCleanable(folder)}
                    onChange={() => onToggle(folder)}
                  />
                  {folder.relative}
                </label>
              </td>
              <td className="number">
                {formatSize(folder.bytes, language)}
                {folders.length > 1 && (
                  <meter max={largest || 1} value={folder.bytes} aria-hidden="true" />
                )}
              </td>
              <td>
                {folder.blocker ? (
                  <span className="tag blocked">{t.blocked}</span>
                ) : (
                  !folder.rule && (
                    <span className={`tag ${folder.selection}`}>
                      {t.selectionName[folder.selection]}
                    </span>
                  )
                )}
                {onRule && (
                  <select
                    className={`rule ${folder.rule ?? "default"}`}
                    aria-label={`${t.ruleFor} ${folder.relative}`}
                    value={folder.rule ?? "default"}
                    onChange={(e) => {
                      const value = e.target.value as Rule | "default";
                      onRule(folder, value === "default" ? null : value);
                    }}
                  >
                    {(["default", "always", "never"] as const).map((name) => (
                      <option key={name} value={name}>
                        {t.ruleName[name]}
                      </option>
                    ))}
                  </select>
                )}
              </td>
              <td>
                {folder.blocker ? (
                  <Reason reason={folder.blocker} names={t.blocker} />
                ) : folder.rule === "never" ? (
                  t.ignored
                ) : (
                  t.recoveryText[folder.recovery]
                )}
                {isCleanable(folder) &&
                  folder.warnings.map((w) => (
                    <span key={w.code} className="note">
                      <Reason reason={w} names={t.warning} />
                    </span>
                  ))}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
      {folders.some((f) => f.unreadable > 0) && <p>{t.unreadable}</p>}
    </>
  );
}

/** Motivo traducido, seguido del archivo o programa al que se refiere. */
export function Reason<Code extends string>({
  reason,
  names,
}: {
  reason: { code: Code; detail?: string };
  names: Record<Code, string>;
}) {
  return (
    <>
      {names[reason.code]}
      {reason.detail && (
        <>
          {" "}
          <code>{reason.detail}</code>
        </>
      )}
    </>
  );
}

