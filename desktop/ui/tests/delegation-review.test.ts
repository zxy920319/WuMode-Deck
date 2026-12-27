// @vitest-environment jsdom
import { it, expect, vi } from "vitest";
import { mount, flushPromises } from "@vue/test-utils";
import DelegationReview from "../src/DelegationReview.vue";
import { group } from "../src/delegationReview";
const invoke = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke }));
it("opens two read-only views, discards late results and stale actions after recovery", async () => {
  const rows = [
    "pending",
    "recovered",
    "newer",
    "approval",
    "done",
    "interrupted",
    "unknown",
    "running",
  ].map((category, i) => ({
    cursor: Array(16).fill(i + 1),
    phase: "proposed",
    pending: i === 0 ? 1 : 0,
    request: "ref-" + i,
    ticket: "ticket-" + i,
    started: 1,
    tool: "codex",
    review: { category, epoch: i + 1, last_at: 123 },
  }));
  const props = { rows, labels: {}, loading: false, failed: false };
  const a = mount(DelegationReview, { props }),
    b = mount(DelegationReview, { props });
  expect(invoke).not.toHaveBeenCalled();
  expect(a.findAll("summary").map((x) => x.text())).toEqual([
    "待核对 · 4",
    "观察中 · 1",
    "无需续跑 · 3",
  ]);
  expect(a.text()).toContain("已自行补齐回执");
  expect(a.text()).toContain("已有更新的执行");
  expect(a.text()).toContain("原进程仍在运行");
  let finish!: (v: unknown) => void;
  invoke.mockImplementationOnce(
    () =>
      new Promise((r) => {
        finish = r;
      }),
  );
  await a.get("button").trigger("click");
  const local = {
    ...rows[0],
    epoch: 1,
    execution: crypto.randomUUID(),
    last_at: 123,
    state: "pending",
    pending: [9],
    pointer: {
      project_id: crypto.randomUUID(),
      ticket_id: crypto.randomUUID(),
    },
  };
  const payload = { local, remote: { status: "unknown" } };
  invoke.mockResolvedValueOnce({
    payload: {
      ...payload,
      local: { ...local, review: rows[1].review, pending: [] },
    },
  });
  await b.get("button").trigger("click");
  await flushPromises();
  expect(b.text()).toContain("无法验证记录");
  await a.setProps({ rows: rows.slice(1) });
  finish({ payload });
  await flushPromises();
  expect(a.text()).not.toContain("ref-0");
  expect(a.text() + b.text()).not.toContain("复制票据指针");
  expect(invoke.mock.calls.map(([op]) => op)).toEqual([
    "task_context",
    "task_context",
  ]);
  expect(group({ category: "ready", receipt: "unknown" })).toBe(0);
  expect(group({ category: "ready", receipt: "received" })).toBe(2);
  a.unmount();
  b.unmount();
});
