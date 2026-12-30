import type { ChangedFile, GitStatus } from "./api";
import { describePath } from "./filePath";
import type { Texts } from "./i18n";

interface Props {
  file: ChangedFile;
  /** Su archivo `.meta` también cambió. */
  withMeta?: boolean;
  git: GitStatus;
  project: string;
  t: Texts;
}

/**
 * Nombre con extensión y, debajo, el cambio y la carpeta. Si falta espacio se
 * recorta el nombre, nunca la extensión; de la carpeta queda el final.
 */
export function FileName({ file, withMeta, git, project, t }: Props) {
  const label = describePath(file.path, git.root, project);
  const before = file.from && describePath(file.from, git.root, project);
  return (
    <>
      <span className="file-name">
        <span className="name">{label.stem}</span>
        {label.extension}
        {withMeta && <span className="meta-file">+ .meta</span>}
      </span>
      <span className="file-place">
        <span className={`change ${file.change}`}>{t.change[file.change]}</span>
        <span className="folder">
          <bdi>{label.outside ? `${t.outside} ${label.folder}` : label.folder}</bdi>
        </span>
      </span>
      {before && (
        <span className="file-place">
          <span>{t.before}</span>
          <span className="folder">
            <bdi>
              {before.folder !== label.folder && before.folder && `${before.folder}/`}
              {before.stem + before.extension}
            </bdi>
          </span>
        </span>
      )}
    </>
  );
}
