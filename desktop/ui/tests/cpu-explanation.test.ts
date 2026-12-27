// @vitest-environment jsdom
import { mount, flushPromises } from "@vue/test-utils";
import { expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import CpuExplanation from "../src/CpuExplanation.vue";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
const call = vi.mocked(invoke);
const sources = [
  { id: "one", label: "Codex", destination: "OpenAI", preferred: true },
  {
    id: "two",
    label: "local",
    destination: "回环服务，可能转发",
    preferred: false,
  },
];
it("sends only subscription and request IDs and cancels abandoned explanations", async () => {
  call.mockReset().mockResolvedValueOnce(sources);
  const v = mount(CpuExplanation, { props: { generation: 7 } });
  await flushPromises();
  expect(call.mock.calls).toEqual([["analysis_sources"]]);
  call.mockClear();
  let finish!: (result: unknown) => void;
  call
    .mockImplementationOnce(
      () =>
        new Promise((resolve) => {
          finish = resolve;
        }),
    )
    .mockResolvedValueOnce(undefined);
  await v.get("button").trigger("click");
  expect(call).toHaveBeenCalledWith("explain_cpu", {
    generation: 7,
    request: expect.any(Number),
    choice: "one",
  });
  await v.get("button").trigger("click");
  expect(call).toHaveBeenCalledWith("cancel_cpu", {
    generation: 7,
    request: expect.any(Number),
  });
  finish({ decision: "late" });
  await flushPromises();
  expect(v.text()).not.toContain("late");
  call.mockResolvedValueOnce({
    decision: "<b>check</b>",
    limits: "few samples",
    evidence: "sample",
    next: "wait",
  });
  await v.get("button").trigger("click");
  await flushPromises();
  expect(v.text()).toContain("few samples");
  expect(v.find("b").exists()).toBe(false);
  call.mockRejectedValueOnce("credential");
  await v.get("button").trigger("click");
  await flushPromises();
  expect(v.text()).toContain("Windows 凭据管理器");
  expect(v.text()).not.toContain("few samples");
  v.unmount();
});

it("returns focus to the model after saving or clearing its default", async () => {
  localStorage.clear();
  call.mockReset().mockResolvedValueOnce(sources);
  const v = mount(CpuExplanation, { attachTo: document.body, props: { generation: 7 } });
  try {
    await flushPromises();
    const model = v.get("select");
    await model.setValue("two");
    expect(model.attributes("title")).toContain("回环服务，可能转发");
    for (const label of ["设为此功能默认", "恢复跟随 AI 设置"]) {
      const button = v.findAll("button").find(b => b.text() === label)!;
      button.element.focus();
      await button.trigger("click");
      expect(document.activeElement).toBe(model.element);
    }
    expect(model.element.value).toBe("one");
    expect(call.mock.calls).toEqual([["analysis_sources"]]);
  } finally {
    v.unmount();
    localStorage.clear();
  }
});

it("uses the chosen route once, remembers only on request, and stops on a stale preference", async () => {
  localStorage.clear();
  call.mockReset().mockResolvedValueOnce(sources);
  const v = mount(CpuExplanation, { props: { generation: 7 } });
  await flushPromises();
  await v.get("select").setValue("two");
  expect(v.text()).toContain("仅本次");
  expect(call).toHaveBeenCalledTimes(1);
  call.mockRejectedValueOnce("denied");
  await v.get("button").trigger("click");
  await flushPromises();
  expect(call.mock.calls[1][1]).toMatchObject({ choice: "two" });
  expect(v.get("select").element.value).toBe("one");
  expect(localStorage.length).toBe(0);
  await v.get("select").setValue("two");
  await v
    .findAll("button")
    .find((b) => b.text() === "设为此功能默认")!
    .trigger("click");
  expect(localStorage.getItem("cpu-analysis.model")).toBe("two");
  expect(localStorage.getItem("space-map.model")).toBeNull();
  v.unmount();
  call.mockResolvedValueOnce(sources.slice(0, 1));
  const stale = mount(CpuExplanation, { props: { generation: 7 } });
  await flushPromises();
  expect(stale.get("select").element.value).toBe("");
  expect(stale.get("button").attributes("disabled")).toBeDefined();
  expect(stale.text()).toContain("原偏好不可用");
  stale.unmount();
  localStorage.clear();
});
