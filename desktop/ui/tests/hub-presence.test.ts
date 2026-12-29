// @vitest-environment jsdom
import { it, expect, vi } from "vitest";
import { mount, flushPromises } from "@vue/test-utils";
import { defineComponent } from "vue";
import { provideHub, notifyHub } from "../src/hubPresence";
import { invoke } from "@tauri-apps/api/core";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

it("distinguishes never paired, unavailable, restricted and restored without remote probes", async () => {
  const read = vi.mocked(invoke);
  read.mockResolvedValue(false);
  const v = mount(defineComponent({ setup: provideHub, template: '<i>{{configured}}</i>' }));
  await flushPromises();
  expect(v.vm.paired).toBe(false);
  read.mockResolvedValue(true);
  notifyHub("verified");
  await flushPromises();
  expect(v.text()).toBe("true");
  read.mockRejectedValueOnce("offline");
  await v.vm.refresh();
  expect(v.text()).toBe("true");
  notifyHub("restricted");
  await flushPromises();
  expect(v.text()).toBe("false");
  notifyHub("verified");
  await flushPromises();
  expect(v.text()).toBe("true");
  let resume!: (v: boolean) => void;
  read.mockReturnValueOnce(new Promise<boolean>(resolve => {resume = resolve}));
  const stale = v.vm.refresh();
  read.mockResolvedValue(false);
  notifyHub("disconnected");
  resume(true);
  await stale;
  await flushPromises();
  expect(v.text()).toBe("false");
  expect(read.mock.calls.every(([cmd]) => cmd === "deck_pairing")).toBe(true);
  v.unmount();
});
