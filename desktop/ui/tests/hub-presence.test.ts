// @vitest-environment jsdom
import { it, expect, vi } from "vitest";
import { mount, flushPromises } from "@vue/test-utils";
import { inject, defineComponent, type Ref } from "vue";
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
  expect(read.mock.calls.every(([cmd]) => cmd === "deck_pairing" || cmd === "deck_budget_scopes")).toBe(true);
  v.unmount();
});

it("removes a failed budget scope without losing the paired task view", async () => {
  const read = vi.mocked(invoke);
  read.mockResolvedValueOnce(true).mockResolvedValueOnce(["studio/deck"]);
  const v = mount(defineComponent({ setup: provideHub, template: "<i/>" }));
  await flushPromises();
  expect(v.vm.grants).toEqual({ hub: true, configuration: true, budget: true, terminal: false });
  read.mockResolvedValueOnce(true).mockRejectedValueOnce("budget unavailable");
  await v.vm.refresh();
  expect(v.vm.grants).toEqual({ hub: true, configuration: true, budget: false, terminal: false });
  read.mockRejectedValueOnce("pairing unavailable");
  await v.vm.refresh();
  expect(v.vm.grants).toEqual({ hub: false, configuration: false, budget: false, terminal: false });
  v.unmount();
});

it("drops the old device immediately and ignores late grants after changing identity", async () => {
  const read = vi.mocked(invoke);
  read.mockResolvedValueOnce(true).mockResolvedValueOnce(["studio/deck"]);
  let repository!: Ref<string>;
  const Child = defineComponent({
    setup() { repository = inject<Ref<string>>("deckRepository")!; },
    template: "<i/>",
  });
  const v = mount(defineComponent({ components: { Child }, setup: provideHub, template: "<Child/>" }));
  try {
    await flushPromises();
    repository.value = "https://github.com/Studio/Deck.git";
    expect(v.vm.grants.budget).toBe(true);
    repository.value = "studio/api";
    expect(v.vm.grants.budget).toBe(false);
    let resolve!: (keys: string[]) => void;
    read.mockResolvedValueOnce(true).mockReturnValueOnce(new Promise<string[]>(r => resolve = r));
    const pending = v.vm.refresh();
    await flushPromises();
    repository.value = "studio/deck";
    read.mockResolvedValueOnce(true).mockResolvedValueOnce([null, "", "studio/api"]);
    notifyHub("verified");
    expect(v.vm.grants.hub).toBe(false);
    expect(v.vm.grants.budget).toBe(false);
    await flushPromises();
    resolve(["studio/deck"]);
    await pending;
    expect(v.vm.grants.budget).toBe(false);
    repository.value = "studio/api";
    expect(v.vm.grants.budget).toBe(true);
    read.mockResolvedValueOnce(true);
    notifyHub("restricted");
    expect(v.vm.grants.budget).toBe(false);
    await flushPromises();
    expect(v.vm.grants.hub).toBe(false);
  } finally { v.unmount(); }
});
