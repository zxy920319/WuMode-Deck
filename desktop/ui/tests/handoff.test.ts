// @vitest-environment jsdom
import { mount, flushPromises } from "@vue/test-utils";
import { it, expect, vi } from "vitest";
import { consume, animate, pointer, type Receipt } from "../src/handoff";
import ExecutionContext from "../src/ExecutionContext.vue";
const invoke = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke }));
const execution = crypto.randomUUID();
const safe = {
  project_id: crypto.randomUUID(),
  ticket_id: crypto.randomUUID(),
};
const extra = {
  ...safe,
  memory: "private-canary",
  native: "file:///secret",
  prompt: "do not send",
};
it("plays only a fresh receipt once for this target and never forwards content", () => {
  const e: Receipt = {
    event_id: crypto.randomUUID(),
    type: "handoff",
    target_ref: execution,
    expires_at: Date.now() + 6000,
    status: "received",
  };
  for (const status of ["unknown", "requested", "target", "preview"] as const)
    expect(consume({ ...e, status }, execution)).toBe(false);
  expect(consume(e, execution, e.expires_at)).toBe(false);
  expect(consume(e, crypto.randomUUID())).toBe(false);
  invoke.mockResolvedValue(false);
  const dirty = { ...e, ...extra };
  animate(dirty, execution);
  animate(dirty, execution);
  expect(invoke).toHaveBeenCalledTimes(1);
  expect(invoke.mock.calls[0][0]).toBe("waza_fire");
  expect(JSON.stringify(invoke.mock.calls)).not.toContain("private-canary");
  invoke.mockClear();
});
it("unsupported tool previews only the pointer, rechecks and distinguishes copy from delivery", async () => {
  expect(pointer(extra)).toBe(JSON.stringify(safe));
  const writeText = vi
    .fn()
    .mockRejectedValueOnce(Error())
    .mockResolvedValue(undefined);
  Object.defineProperty(navigator, "clipboard", {
    value: { writeText },
    configurable: true,
  });
  const local = {
    pointer: extra,
    execution,
    epoch: 1,
    state: "observed",
    phase: "proposed",
    pending: [],
    last_at: 1,
    adapters: [{ tool: "gemini", result: "manual" }],
  };
  const reply = { payload: { local, remote: { status: "unknown" } } };
  invoke.mockResolvedValue(reply);
  const w = mount(ExecutionContext, {
    props: {
      cursor: Array(16).fill(1),
      phase: "proposed",
      pending: 0,
      labels: {},
    },
  });
  await w.get("button").trigger("click");
  await flushPromises();
  expect(w.text()).toContain("Gemini CLI");
  expect(w.text()).toContain("仅手动交接");
  expect(w.text()).not.toContain("private-canary");
  expect(writeText).not.toHaveBeenCalled();
  const click = async () => {
    await w.get("details button").trigger("click");
    await flushPromises();
  };
  await click();
  expect(w.text()).toContain("未能确认复制");
  await click();
  expect(w.text()).toContain("尚未确认接收");
  expect(writeText).toHaveBeenCalledWith(JSON.stringify(safe));
  invoke.mockResolvedValueOnce({
    payload: { local: { ...local, state: "historical" } },
  });
  await click();
  expect(writeText).toHaveBeenCalledTimes(2);
  expect(
    invoke.mock.calls.every(([op]) =>
      ["task_context", "waza_fire"].includes(op),
    ),
  ).toBe(true);
  w.unmount();
});
