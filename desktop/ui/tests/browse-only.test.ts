// @vitest-environment jsdom
import { expect, it, vi } from "vitest";
import { defineComponent } from "vue";
import { mount, flushPromises, DOMWrapper } from "@vue/test-utils";
import { createPinia } from "pinia";
import { invoke } from "@tauri-apps/api/core";
import { provideHub, notifyHub } from "../src/hubPresence";
import { useDiscovery } from "../src/discoveryState";
import Home from "../src/DiscoveryHome.vue";
import Finder from "../src/FunctionSearch.vue";
import Register from "../src/DiscoveryRegister.vue";
import Create from "../src/DiscoveryCreate.vue";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

it("shows the chosen copy location and cancels without creating or running a task", async () => {
  const read = vi.mocked(invoke).mockReset();
  const app = mount(defineComponent({
    components: { Create },
    setup() {
      const { state } = useDiscovery();
      state.panel = "newTask";
      Object.assign(state.draft, {
        repo: "D:/repo", parent: "D:/copies", title: "Test", selection: 2,
      });
      return { state };
    },
    template: '<Create v-if="state.panel" />',
  }), { global: {
    stubs: { DeckDialog: { template: "<aside><slot/><slot name='actions'/></aside>" } },
  } });
  try {
    expect(app.text()).toContain("D:/copies");
    expect(app.text()).toContain("不自动执行");
    await app.findAll("button").find(b => b.text() === "取消")!.trigger("click");
    expect(app.find("aside").exists()).toBe(false);
    expect(read).not.toHaveBeenCalled();
  } finally { app.unmount(); }
});

it.each(["unpaired", "denied", "disconnected", "restricted"] as const)(
  "searching, navigating and cancelling a draft issue only scoped reads (%s)",
  async scenario => {
    const read = vi.mocked(invoke).mockReset();
    const startsPaired = scenario === "disconnected" || scenario === "restricted";
    let paired = startsPaired;
    read.mockImplementation(async op => {
      if (op === "deck_pairing") {
        if (scenario === "denied") throw Error("denied");
        return paired;
      }
      if (op === "deck_budget_scopes") return [];
      if (op === "snapshot") throw Error("snapshot unavailable");
      if (op === "project_index") return {
        items: [], choices: [{ id: [1], label: "D:/example" }], tasks: [],
      };
      throw Error("unexpected command");
    });
    const go = vi.fn();
    window.addEventListener("deck-go", go);
    const dialog = HTMLDialogElement.prototype;
    const saved = [dialog.showModal, dialog.close, HTMLElement.prototype.scrollTo] as const;
    dialog.showModal = vi.fn();
    dialog.close = vi.fn();
    HTMLElement.prototype.scrollTo = vi.fn();
    const app = mount(defineComponent({
      components: { Home, Finder, Register },
      setup: () => ({ ...provideHub(), ...useDiscovery() }),
      template: `<Home :online="grants.hub" @go="state.panel = $event"/>
        <Finder active/><Register v-if="state.panel === 'register'"/>`,
    }), { global: {
      plugins: [createPinia()],
      stubs: { DeckDialog: { template: "<aside><slot/><slot name='actions'/></aside>" } },
    } });
    try {
      await flushPromises();
      if (scenario === "restricted" || scenario === "disconnected") {
        expect(app.vm.grants.hub).toBe(true);
        paired = false;
        notifyHub(scenario);
        await flushPromises();
      }
      expect(app.vm.grants.hub).toBe(false);
      await app.get("[data-find-feature]").trigger("click");
      await flushPromises();
      const input = new DOMWrapper(document.querySelector<HTMLInputElement>(".finder input")!);
      await input.setValue("扫描文件夹");
      await input.trigger("keydown", { key: "Enter" });
      await flushPromises();
      expect(go).toHaveBeenCalledTimes(1);
      expect(go.mock.calls[0][0].detail).toBe("scan");
      await app.findAll("button").find(b => b.text() === "登记本机项目")!.trigger("click");
      await flushPromises();
      await app.get("aside .entry").trigger("click");
      await app.findAll("aside button").find(b => b.text() === "取消")!.trigger("click");
      expect(app.find("aside").exists()).toBe(false);
      expect(read.mock.calls.filter(([op]) => op === "project_index"))
        .toEqual([["project_index", { action: { kind: "home" } }]]);
      // Check the entire IPC trace, including any new commands introduced later.
      expect(read.mock.calls.filter(([op]) => op === "snapshot"))
        .toEqual(startsPaired ? [["snapshot"]] : []);
      expect(read.mock.calls.filter(([op]) =>
        !["project_index", "deck_pairing", "deck_budget_scopes", "snapshot"].includes(op)
      )).toEqual([]);
    } finally {
      app.unmount();
      window.removeEventListener("deck-go", go);
      [dialog.showModal, dialog.close, HTMLElement.prototype.scrollTo] = saved;
    }
  },
);
