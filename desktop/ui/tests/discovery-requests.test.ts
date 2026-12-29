// @vitest-environment jsdom
import { it, expect, vi, beforeEach } from "vitest";
import { createPinia, setActivePinia } from "pinia";
import { mount, flushPromises } from "@vue/test-utils";
import { ref } from "vue";
import { useInventory } from "../src/inventory";
import DeskPanel from "../src/DeskPanel.vue";
import TaskHistory from "../src/TaskHistory.vue";
const call = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({
  invoke: (...args: unknown[]) => call(...args),
}));
beforeEach(() => {
  call.mockReset().mockResolvedValue([]);
  setActivePinia(createPinia());
  const s = useInventory();
  s.lastSnapshotAt = Date.now();
  s.state.sequence = 1;
});
it("distinguishes no local work, no Hub, unavailable remote data, actual zero, and deduplicated decision count", async () => {
  const hubConfigured = ref(false),
    deckGrants = ref({ hub: false });
  const inventory = useInventory();
  call.mockImplementation(async (op) =>
    op === "snapshot" ? { ...inventory.state } : [],
  );
  const v = mount(DeskPanel, {
    global: {
      provide: { hubConfigured, deckGrants },
      stubs: { BindingStatus: true, WorkspaceQueue: true, DecisionPanel: true },
    },
  });
  const d = v.get("dialog").element;
  d.showModal = () => {
    d.open = true;
  };
  v.vm.open("inbox");
  await flushPromises();
  const status = () => v.get("[data-queue-status]").text();
  expect(status()).toBe("未连接 Hub");
  expect(v.get("[data-local-empty]").text()).toContain(
    "当前没有需要处理的本机任务",
  );
  hubConfigured.value = true;
  await flushPromises();
  expect(status()).toContain("Hub 已离线");
  deckGrants.value.hub = true;
  await flushPromises();
  expect(status()).toBe("当前没有待处理请求");
  inventory.state.schedule_error = true;
  await flushPromises();
  expect(status()).toBe("远端请求暂不可读");
  inventory.state.schedule_error = false;
  inventory.state.batch = ["one", "two", "one"].map((request) => ({
    request,
    card: { request, phase: "review" },
  })) as typeof inventory.state.batch;
  await flushPromises();
  expect(status()).toBe("待处理请求 · 2");
  inventory.stale = true;
  await flushPromises();
  expect(status()).toBe("远端请求暂不可读");
  expect(
    call.mock.calls.every(
      ([op]) =>
        !["approve_proposal", "stop_proposal", "batch_action"].includes(op),
    ),
  ).toBe(true);
  v.unmount();
});
it("keeps local records usable while offline and only refreshes remote history when verified again", async () => {
  const deckGrants = ref({ hub: false });
  const s = useInventory();
  s.state.proposal = {
    phase: "unknown",
    request: "local-1",
    project: "example",
    ticket: "test",
    revision: 1,
  };
  call.mockImplementation(async (op) =>
    op === "snapshot" ? { ...s.state } : [],
  );
  const v = mount(TaskHistory, {
    global: {
      provide: { hubConfigured: ref(true), deckGrants },
      stubs: {
        InstallCheck: true,
        LocalTask: true,
        Schedule: true,
        Batch: true,
        ExplainScan: true,
        TicketReview: true,
        ExternalIndex: true,
      },
    },
  });
  await flushPromises();
  expect(v.get(".task-list").text()).toContain("local-1");
  expect(v.text()).toContain("Hub 已离线");
  expect(call.mock.calls.some(([op]) => op === "development_history")).toBe(
    false,
  );
  deckGrants.value.hub = true;
  await flushPromises();
  expect(
    call.mock.calls.filter(([op]) => op === "development_history"),
  ).toHaveLength(1);
  expect(v.get(".task-list").text()).toContain("local-1");
  v.unmount();
});
