// @vitest-environment jsdom
import { mount, flushPromises } from "@vue/test-utils";
import { vi, it, expect, beforeEach, afterEach } from "vitest";
import Waza from "../src/WazaSettings.vue";
const call = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke: call }));
beforeEach(() => {
  localStorage.clear();
  call.mockReset().mockResolvedValue(false);
});
afterEach(() => vi.useRealTimers());
it("all three simulated origins share one local, muted entry point", async () => {
  const view = mount(Waza);
  expect(call).not.toHaveBeenCalled();
  for (const origin of ["deck", "hub", "harness"]) {
    await view.get("select").setValue(origin);
    await view.get(".primary").trigger("click");
    await flushPromises();
    expect(call).toHaveBeenLastCalledWith("waza_fire", {
      event: expect.objectContaining({
        origin,
        muted: true,
        target: null,
        custom: false,
      }),
    });
  }
  expect(new Set(call.mock.calls.map(([, x]) => x.event.id)).size).toBe(3);
  view.unmount();
});
it("binds only on request, cancelling a countdown cannot fire late", async () => {
  vi.useFakeTimers();
  const view = mount(Waza);
  const boxes = view.findAll("input[type=checkbox]");
  await boxes[2].setValue(true);
  await view.get(".primary").trigger("click");
  await vi.advanceTimersByTimeAsync(2000);
  expect(call).not.toHaveBeenCalled();
  await boxes[0].setValue(false);
  await vi.advanceTimersByTimeAsync(5000);
  expect(call.mock.calls.map(([op]) => op)).toEqual(["waza_stop"]);
  expect(view.find(".primary").exists()).toBe(false);
  await boxes[0].setValue(true);
  await boxes[1].setValue(false);
  await view.get(".primary").trigger("click");
  await vi.advanceTimersByTimeAsync(3001);
  expect(call.mock.calls.map(([op]) => op)).toEqual([
    "waza_stop",
    "waza_bind",
    "waza_fire",
  ]);
  expect(call.mock.calls[2][1].event.target).toBe(call.mock.calls[1][1].token);
  expect(call.mock.calls[2][1].event.muted).toBe(false);
  view.unmount();
});
it("bad archives cannot reach native playback", async () => {
  const view = mount(Waza);
  const input = view.get("input[type=file]");
  Object.defineProperty(input.element, "files", {
    value: [
      {
        name: "bad.waza",
        size: 4,
        arrayBuffer: async () => new ArrayBuffer(4),
      },
    ],
  });
  await input.trigger("change");
  await view.get(".primary").trigger("click");
  await flushPromises();
  expect(call).not.toHaveBeenCalled();
  expect(view.get("[role=status]").text()).toContain("无法读取");
  view.unmount();
});
