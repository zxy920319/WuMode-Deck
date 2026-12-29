export interface GrantCheck {
  repo: string;
  status: string;
  grant: {
    automatic: boolean;
    hours: number;
    types?: string[];
    keep?: number;
    cap?: number;
    reserve?: number;
  } | null;
}
export interface DeletionReview {
  global: boolean;
  scheduled: boolean;
  paused: boolean;
  running: boolean;
  hour: number;
  roots: string[] | null;
  projects: GrantCheck[] | null;
  budgets: GrantCheck[] | null;
}
export const nonBlank = (value: unknown) =>
  typeof value === "string" && value.trim().length > 0;
const count = (value: unknown) =>
  typeof value === "number" && Number.isSafeInteger(value) && value >= 0;
export function knownProject(v: GrantCheck, budget: boolean) {
  if (!v || !nonBlank(v.repo)) return false;
  const g = v.grant;
  if (g === null) return !budget && v.status === "unapproved";
  if (!g || typeof g.automatic !== "boolean") return false;
  if (!g.automatic) return v.status === "unapproved";
  if (
    ![
      "ready",
      "waiting",
      "protected",
      "outside",
      ...(budget ? ["under"] : []),
    ].includes(v.status) ||
    ![24, 72, 168].includes(g.hours)
  )
    return false;
  return budget
    ? count(g.cap) &&
        count(g.reserve) &&
        !!(g.cap || g.reserve)
    : Array.isArray(g.types) &&
        g.types.length > 0 &&
        g.types.every(nonBlank) &&
        count(g.keep);
}
export function reviewKnown(v: DeletionReview | undefined) {
  return (
    !!v &&
    typeof v.global === "boolean" &&
    typeof v.scheduled === "boolean" &&
    typeof v.paused === "boolean" &&
    typeof v.running === "boolean" &&
    Number.isInteger(v.hour) &&
    v.hour >= 0 &&
    v.hour < 24 &&
    Array.isArray(v.roots) &&
    (!v.scheduled || v.roots.length > 0) &&
    v.roots.every(nonBlank) &&
    Array.isArray(v.projects) &&
    v.projects.every((p) => knownProject(p, false)) &&
    Array.isArray(v.budgets) &&
    v.budgets.every((p) => knownProject(p, true))
  );
}
