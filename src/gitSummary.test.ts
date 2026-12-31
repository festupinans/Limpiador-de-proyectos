import { expect, test } from "vitest";
import type { GitStatus } from "./api";
import { gitSummary } from "./gitSummary";
import { texts } from "./i18n";

const summary = (status: Partial<GitStatus>) =>
  gitSummary(
    {
      status: "ready",
      value: {
        root: "/p",
        branch: "main",
        upstream: "origin/main",
        hasRemote: true,
        hasCommits: true,
        ahead: 0,
        behind: 0,
        files: [],
        fileCount: 0,
        lastFetch: null,
    merging: false,
    pullRequest: null,
        ...status,
      },
    },
    texts.es,
  );

test("resume lo pendiente de un proyecto", () => {
  expect(summary({})).toBe("al día");
  expect(summary({ fileCount: 3, ahead: 2, behind: 1 })).toBe(
    "3 sin commit · 2 sin subir · 1 sin bajar",
  );
});

test("sin remoto nunca dice que está al día", () => {
  expect(summary({ hasRemote: false, ahead: 4 })).toBe("sin remoto");
});

test("distingue un proyecto sin git de un error", () => {
  const error = (code: "notARepository" | "gitMissing") =>
    gitSummary({ status: "error", error: { code } }, texts.es);
  expect(error("notARepository")).toBe("sin git");
  expect(error("gitMissing")).toContain("No se encontró git");
});
