// @vitest-environment jsdom
import { ref } from "vue";
import { beforeEach, expect, it, vi } from "vitest";
import { mount, flushPromises } from "@vue/test-utils";
import { createPinia, setActivePinia } from "pinia";
import { useInventory } from "../src/inventory";
import { useDevelopment } from "../src/development";
import TaskHistory from "../src/TaskHistory.vue";
import DecisionPanel from "../src/DecisionPanel.vue";

const invoke = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke: (...args: unknown[]) => invoke(...args) }));
beforeEach(() => {
  invoke.mockReset();
  setActivePinia(createPinia());
  const s = useInventory();
  s.lastSnapshotAt = Date.now();
  s.state.failure = false;
});
const mountTasks = (configured = ref(true)) => mount(TaskHistory, {
  props: { connected: true },
  global: { provide: { hubConfigured: configured }, stubs: {
    InstallCheck: true, LocalTask: true, Schedule: true, Batch: true,
    ExplainScan: true, TicketReview: true, ExternalIndex: true,
  }},
});
it("counts the two verified local requests even if Hub fails and retries Hub alone", async () => {
  const s = useInventory();
  s.state.batch = ["one", "two"].map(request => ({ card: { phase: "review", request } })) as typeof s.state.batch;
  invoke.mockImplementation(async op => { if (op === "development_history") throw Error(); return []; });
  const v = mountTasks();
  await flushPromises();
  expect(v.get(".source-count").text()).toBe("本机 2 项 · Hub 未核对");
  expect(v.findAll(".task-list .wu-row")).toHaveLength(2);
  invoke.mockClear().mockResolvedValue([]);
  await v.get(".source-retry button").trigger("click");
  await flushPromises();
  expect(invoke.mock.calls.map(c => c[0])).toEqual(["development_history"]);
  expect(v.get(".source-count").text()).toBe("本机 2 项 · Hub 0 项");
  s.lastSnapshotAt -= 6000;
  await flushPromises();
  expect(v.get(".source-count").text()).toBe("本机未核对 · Hub 0 项");
  expect(v.text()).toContain("本机上次读取");
  v.unmount();
});
it("does not count unconfigured Hub or accept late data after disconnection", async () => {
  const configured = ref(false);
  invoke.mockResolvedValue([]);
  const v = mountTasks(configured);
  await flushPromises();
  expect(invoke.mock.calls.some(c => c[0] === "development_history")).toBe(false);
  expect(v.get(".source-count").text()).toBe("本机 0 项");
  configured.value = true;
  await flushPromises();
  const dev = useDevelopment();
  let resolve!: (rows: unknown[]) => void;
  invoke.mockReturnValue(new Promise(res => { resolve = res; }));
  const read = dev.refresh();
  configured.value = false;
  await flushPromises();
  resolve([{ request: "old", phase: "pending" }]);
  await read;
  expect(dev.rows).toHaveLength(0);
  expect(dev.checkedAt).toBe(0);
  v.unmount();
});
it("separates unavailable decisions from a verified zero and retries just that source", async () => {
  const v = mount(DecisionPanel, { props: {
    data: { sessions: { decisions: [] } }, failures: { trees: "unknown" },
  } });
  expect(v.get("[data-decision-count]").text()).toBe("—");
  await v.findAll("button").find(b => b.text() === "仅重试未核对来源")!.trigger("click");
  expect(v.emitted("refresh")).toEqual([["trees"]]);
  await v.setProps({ failures: {} });
  expect(v.get("[data-decision-count]").text()).toBe("0");
  v.unmount();
});
