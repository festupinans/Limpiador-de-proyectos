import type { AppError } from "./api";
import type { Texts } from "./i18n";

/** Mensaje traducido y, debajo, el detalle técnico si lo hay. */
export function ErrorText({ error, t }: { error: AppError; t: Texts }) {
  return (
    <span>
      {t.error[error.code]}
      {error.detail && <code className="detail-text">{error.detail}</code>}
    </span>
  );
}
