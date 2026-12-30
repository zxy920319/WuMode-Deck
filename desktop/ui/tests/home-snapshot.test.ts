// @vitest-environment jsdom
import { expect, it, vi } from "vitest";
import { defineComponent } from "vue";
import { mount, flushPromises } from "@vue/test-utils";
import { createPinia } from "pinia";
import { invoke } from "@tauri-apps/api/core";
import { provideHub, notifyHub } from "../src/hubPresence";
import { useDiscovery, time } from "../src/discoveryState";
import Home from "../src/DiscoveryHome.vue";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

it("keeps local evidence independent of pairing errors and discards late results after a scope change", async () => {
  const local = { items: [], choices: [], tasks: [] };
  const read = vi.mocked(invoke);
  read.mockImplementation(async op => op === "project_index" ? local : false);
  const app = mount(defineComponent({
    components: { Home },
    setup: () => ({ ...provideHub(), ...useDiscovery() }),
    template: '<Home :online="grants.hub" :pairing="pairing" />',
  }), { global: { plugins: [createPinia()] } });
  try {
    await flushPromises();
    const stamp = app.vm.state.checkedAt;
    expect(stamp).toBeDefined();
    expect(app.vm.pairing.status).toBe("unpaired");
    read.mockRejectedValueOnce(Error());
    await app.vm.refresh();
    expect(app.text()).toContain("配对状态暂时无法核实");
    expect(app.find(".starter").exists()).toBe(true);
    read.mockRejectedValueOnce(Error());
    await app.vm.load();
    expect(app.text()).toContain(time(stamp));
    read.mockClear();
    await app.get("[role=alert] button").trigger("click");
    await flushPromises();
    expect(read.mock.calls).toEqual([["project_index", { action: { kind: "home" } }]]);
    expect(app.vm.state.readError).toBe("");
    let resolve!: (value: boolean) => void;
    const promise = new Promise<boolean>(done => { resolve = done; });
    read.mockReturnValueOnce(promise);
    const old = app.vm.refresh();
    notifyHub("restricted");
    resolve(true);
    await old;
    await flushPromises();
    expect(app.vm.pairing.status).toBe("restricted");
    expect(app.vm.grants.hub).toBe(false);
    expect(app.find(".starter").exists()).toBe(true);
  } finally { app.unmount(); }
});
