import { useEffect, useState } from "react";
import { load, type Diff, type Loadable } from "./api";
import { ErrorText } from "./ErrorText";
import type { Texts } from "./i18n";

interface Props {
  /** Pide la diferencia. Debe conservar su identidad mientras no cambie el elemento. */
  request: () => Promise<Diff>;
  t: Texts;
}

export function DiffView({ request, t }: Props) {
  const [diff, setDiff] = useState<Loadable<Diff>>({ status: "loading" });

  useEffect(() => {
    let current = true;
    setDiff({ status: "loading" });
    void load(request()).then((result) => {
      if (current) setDiff(result);
    });
    return () => {
      current = false;
    };
  }, [request]);

  if (diff.status === "loading") return <p>{t.loading}</p>;
  if (diff.status === "error") {
    return (
      <p>
        <ErrorText error={diff.error} t={t} />
      </p>
    );
  }
  const { text, truncated } = diff.value;
  if (!text.trim()) return <p>{t.noText}</p>;
  return (
    <>
      {truncated && <p>{t.truncated}</p>}
      <pre className="diff">
        {classify(text).map(([line, kind], i) => (
          <span key={i} className={kind}>
            {line}
            {"\n"}
          </span>
        ))}
      </pre>
    </>
  );
}

type LineKind = "added" | "removed" | "hunk" | "meta" | "same";

/** Las cabeceras `---` y `+++` solo aparecen antes del primer bloque `@@`. */
export function classify(text: string): [string, LineKind][] {
  let header = true;
  return text
    .replace(/\n$/, "")
    .split("\n")
    .map((line) => {
      if (line.startsWith("diff --")) header = true;
      if (line.startsWith("@@")) {
        header = false;
        return [line, "hunk"];
      }
      if (header) return [line, "meta"];
      if (line.startsWith("+")) return [line, "added"];
      if (line.startsWith("-")) return [line, "removed"];
      return [line, "same"];
    });
}
