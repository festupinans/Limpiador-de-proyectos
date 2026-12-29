import { expect, test } from "vitest";
import { classify } from "./DiffView";

test("no confunde el contenido con las cabeceras", () => {
  const text = "diff --git a/x b/x\n--- a/x\n+++ b/x\n@@ -1 +1 @@\n--- lista\n+++ suma\n igual\n";
  expect(classify(text).map(([, kind]) => kind)).toEqual([
    "meta",
    "meta",
    "meta",
    "hunk",
    "removed",
    "added",
    "same",
  ]);
});
