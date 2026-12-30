// @vitest-environment jsdom
import { expect, it, vi } from "vitest";
import { ref } from "vue";
import { flushPromises, mount } from "@vue/test-utils";
import { invoke } from "@tauri-apps/api/core";
import AiPage from "../src/AiPage.vue";
import ToolInstances from "../src/ToolInstances.vue";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
it("queries the current CLI account on demand without Hub or a filter and separates feature defaults", async () => {
  const call = vi.mocked(invoke);
  const global = { provide: { hubConfigured: ref(false) } };
  const standalone = mount(ToolInstances, {
    global,
    props: { tools: { agy: "AGY" } },
  });
  expect(standalone.find("details").exists()).toBe(false);
  standalone.unmount();
  call.mockImplementation(async (op, args: any) => {
    if (op === "model_settings_read") return { revision: 1, preference: null };
    if (op === "ai_catalog") return [];
    if (op === "analysis_sources")
      return [
        {
          id: "base",
          label: "BaseCLI",
          preferred: true,
          destination: "Google",
        },
        {
          id: "other",
          label: "OverrideCLI",
          preferred: false,
          destination: "Other",
        },
      ];
    if (op === "local_analysis_sources")
      return { config: { name: args.purpose, endpoint: { port: 1000 } } };
    if (op === "agy_usage")
      return {
        recordedAt: 100,
        version: "2.0",
        windows: [{ id: "gemini-weekly", remainingPercent: 21, resetsAt:null }],
      };
    return false;
  });
  localStorage.setItem("cpu-analysis.model", "other");
  const v = mount(AiPage, { global });
  await flushPromises();
  expect(call.mock.calls.some(([op]) => op === "agy_usage")).toBe(false);
  await v.get('[data-ux="quota"]').trigger("click");
  await flushPromises();
  expect(call).toHaveBeenLastCalledWith("agy_usage");
  expect(v.text()).toContain("21%");
  const panel = v.get("[data-destinations]");
  (panel.element as HTMLDetailsElement).open = true;
  await panel.trigger("toggle");
  await flushPromises();
  expect(panel.get("[data-default-route]").text()).toContain("默认 AI");
  expect(panel.text()).toContain("CPU · OverrideCLI");
  expect(panel.text()).toContain("整次盘点使用独立服务");
  expect(panel.text()).toContain("不附加文件正文");
  expect(panel.text()).toContain("inventory · 127.0.0.1:1000");
  expect(panel.text()).toContain("空间地图 · BaseCLI");
  expect(panel.text()).toContain("review · 127.0.0.1:1000");
  expect(panel.text()).toContain("inventory · 127.0.0.1:1000");
  expect(call.mock.calls.some(([op]) => op === "tool_instances")).toBe(false);
  v.unmount();
  localStorage.removeItem("cpu-analysis.model");
});
