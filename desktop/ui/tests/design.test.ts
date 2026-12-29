import { describe, expect, it } from "vitest";
import { readFileSync } from "node:fs";
import { pages } from "../src/patterns/gallery";
const read = (path: string) =>
  readFileSync(new URL(path, import.meta.url), "utf8");
const doc = read("../../../DESIGN.md");
const css = read("../src/design/tokens.css");
const values = Object.fromEntries(
  Array.from(css.matchAll(/--([\w-]+):\s*([^;]+);/g), (m) => [m[1], m[2]]),
);
const names: Record<string, string> = {
  primary: "wu-accent",
  "primary-hover": "deck-primary-hover",
  "selected-bg": "deck-selected",
  "neutral-bg": "deck-canvas",
  paper: "deck-paper",
  ink: "wu-ink",
  muted: "wu-muted",
  line: "wu-divider",
  rail: "deck-rail",
  "rail-ink": "deck-rail-text",
  "rail-selected": "deck-rail-active",
  focus: "deck-focus",
  "warning-ink": "deck-warning",
  "success-ink": "deck-success",
  danger: "deck-danger",
  nav: "deck-nav-radius",
  control: "wu-control",
  panel: "deck-panel-radius",
  ...Object.fromEntries(
    ["xs", "sm", "md", "lg", "xl"].map((size) => [size, "deck-space-" + size]),
  ),
};
describe("Deck design system", () => {
  it("keeps the documented palette, spacing and shape values in sync", () => {
    const front = doc.split(/^---\s*$/m)[1];
    for (const [name, key] of Object.entries(names)) {
      expect(values[key], key).toBeTruthy();
      expect(front).toContain("  " + name + ': "' + values[key] + '"');
    }
    expect(parseInt(values["deck-action-height"])).toBeGreaterThanOrEqual(44);
  });
  it("preserves readable semantic text contrast", () => {
    function luminance(key: string) {
      const parts = values[key]
        .slice(1)
        .match(/../g)!
        .map((h) => parseInt(h, 16) / 255)
        .map((v) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4));
      return 0.2126 * parts[0] + 0.7152 * parts[1] + 0.0722 * parts[2];
    }
    for (const [dark, light] of [
      ["wu-ink", "deck-paper"],
      ["wu-muted", "deck-canvas"],
      ["wu-accent", "deck-paper"],
      ["deck-rail-active", "deck-rail-text"],
      ...["success", "warning", "danger"].map((k) => [
        "deck-" + k,
        "deck-" + k + "-bg",
      ]),
    ]) {
      expect(
        (luminance(light) + 0.05) / (luminance(dark) + 0.05),
        dark,
      ).toBeGreaterThanOrEqual(4.5);
    }
  });
  it("locates each example and keeps the preview out of production inputs", () => {
    for (const [id] of pages.slice(0, 8))
      expect(doc).toContain("[#" + id + "]");
    expect(read("../vite.config.ts")).not.toContain("patterns.html");
    expect(read("../src/main.ts")).not.toContain("/patterns");
  });
});
