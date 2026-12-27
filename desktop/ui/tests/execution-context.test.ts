// @vitest-environment jsdom
import { mount, flushPromises } from "@vue/test-utils";
import { expect, it, vi } from "vitest";
import ExecutionContext from "../src/ExecutionContext.vue";
const invoke = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke }));
it("checks local receipts first and ignores a late preview after close", async () => {
  const cursor = Array(16).fill(1);
  const w = mount(ExecutionContext, {
    props: {
      cursor,
      phase: "applied",
      pending: 1,
      labels: { applied: "已应用" },
    },
  });
  const local = {
    phase: "applied",
    state: "pending",
    last_at: 1700000000,
    epoch: 1,
    pending: [9],
    delivery: { phase: "removed", merged: "abcdef1234" },
  };
  const reply = { payload: { local, remote: { status: "unknown" } } };
  invoke.mockResolvedValueOnce(reply);
  await w.get("button").trigger("click");
  await flushPromises();
  expect(invoke).toHaveBeenCalledExactlyOnceWith("task_context", {
    cursor,
    remote: false,
  });
  expect(w.text()).toContain("未读取 Hub");
  expect(w.text()).toContain("原路径已失效");
  expect(w.text()).toContain("abcdef1234");
  expect(w.text()).toContain("待补报序号 9");
  let finish!: (r: unknown) => void;
  invoke.mockImplementationOnce(
    () =>
      new Promise((resolve) => {
        finish = resolve;
      }),
  );
  await w.findAll("button")[1].trigger("click");
  expect(invoke).toHaveBeenLastCalledWith("task_context", {
    cursor,
    remote: true,
  });
  await w.get("button").trigger("click");
  finish({ payload: { local, remote: { status: "complete" } } });
  await flushPromises();
  expect(w.text()).not.toContain("已取得受限预览");
  invoke.mockResolvedValueOnce({
    payload: {
      local: { ...local, state: "historical" },
      remote: reply.payload.remote,
    },
  });
  await w.get("button").trigger("click");
  await flushPromises();
  expect(w.text()).toContain("历史记录");
  expect(w.text()).not.toContain("只读核对 Hub");
  w.unmount();
});
