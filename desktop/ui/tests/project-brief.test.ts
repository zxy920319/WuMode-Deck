// @vitest-environment jsdom
import { mount, flushPromises } from "@vue/test-utils";
import { it, expect, vi } from "vitest";
import ProjectBrief from "../src/ProjectBrief.vue";
const invoke = vi.hoisted(() => vi.fn());
it("rechecks the same source, keeps pins and drops unavailable or unsupported references", async () => {
  const w = mount(ProjectBrief, { props: { project: "p" } });
  const data = (rev: number, status = "verified") => ({
    ...sample,
    guidance: {
      ...sample.guidance,
      shared_charter: {
        status,
        document_id: "reference:wumode-collaboration",
        commit: String(rev).repeat(40),
      },
      sources: [
        {
          kind: "charter.inherited",
          document_id: "follow",
          revision: rev,
          spaces: ["wumode"],
        },
        { kind: "charter.local", document_id: "pin", revision: 1, fixed: true },
      ],
    },
    requirements: [{ kind: "principle", id: "pin", version: 1 }],
  });
  for (const item of [data(1), data(2), data(3, "not_visible"), sample]) {
    invoke.mockResolvedValueOnce(item);
    await w.get("button").trigger("click");
    await flushPromises();
    const ref =
      "shared_charter" in item.guidance
        ? item.guidance.shared_charter
        : undefined;
    if (ref?.status === "verified") {
      expect(w.text()).toContain(ref.commit);
      expect(w.text()).toContain("跟随发布");
      expect(w.text()).toContain("固定修订");
      expect(w.text().split("pin · v1")).toHaveLength(2);
    } else {
      expect(w.text()).toContain("暂时无法核对共享宪章");
      expect(w.text()).not.toContain("reference:");
    }
  }
  expect(
    invoke.mock.calls.every((args) => args[0] === "deck_project_brief"),
  ).toBe(true);
  w.unmount();
  invoke.mockClear();
});
vi.mock("@tauri-apps/api/core", () => ({ invoke }));
const sample = {
  project_id: "p",
  objective: { outcome: "Current outcome" },
  guidance: {
    status: "ready",
    rules: [{ scope: "project", value: "test rule", source: 0 }],
    sources: [{ document_id: "doc", revision: 4 }],
  },
  gaps: ["test gap"],
};
it("reads only on demand and drops results after denial or navigation", async () => {
  const w = mount(ProjectBrief, { props: { project: "p" } });
  expect(invoke).not.toHaveBeenCalled();
  invoke.mockResolvedValueOnce(sample).mockRejectedValueOnce(Error());
  await w.get("button").trigger("click");
  await flushPromises();
  for (const part of ["Current outcome", "doc", "v4", "test rule", "test gap"])
    expect(w.text()).toContain(part);
  await w.get("button").trigger("click");
  await flushPromises();
  expect(w.text()).not.toContain("Current outcome");
  let resolve!: (v: unknown) => void;
  invoke.mockImplementationOnce(() => new Promise((r) => (resolve = r)));
  await w.get("button").trigger("click");
  await w.setProps({ project: "other" });
  resolve(sample);
  await flushPromises();
  expect(w.text()).not.toContain("test rule");
  w.unmount();
});
it("checks ticket identity and hides old content when disconnected", async () => {
  const w = mount(ProjectBrief, { props: { project: "p", ticket: "t" } });
  invoke.mockResolvedValueOnce(sample).mockResolvedValueOnce({
    ...sample,
    ticket_id: "t",
    ticket_key: "T-1",
    task_version: 7,
  });
  await w.get("button").trigger("click");
  await flushPromises();
  expect(w.text()).not.toContain("test rule");
  await w.get("button").trigger("click");
  await flushPromises();
  expect(w.text()).toContain("T-1");
  expect(w.text()).toContain("v7");
  window.dispatchEvent(new Event("offline"));
  await flushPromises();
  expect(w.text()).not.toContain("T-1");
  w.unmount();
});
