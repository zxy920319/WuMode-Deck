// @vitest-environment jsdom
import { mount } from "@vue/test-utils";
import { ref } from "vue";
import { it, expect, vi } from "vitest";
import RelatedFeatures from "../src/RelatedFeatures.vue";
import FeatureDirectory from "../src/FeatureDirectory.vue";
import FeatureFinder from "../src/FeatureFinder.vue";
import {
  accessible,
  byLocale,
  features,
  independent,
  lookup,
  railKeys,
  related,
} from "../src/catalogue";
import { destination, featureId } from "../src/deckNavigation";

it("keeps sidebar and first-run button labels discoverable in both languages", () => {
  for (const en of [false, true]) {
    const rows = byLocale(en).filter((item) => accessible(item, independent));
    const shortcuts = [
      ["monitor", "查看电脑资源", "View system resources"],
      ["scan", "扫描文件夹", "Scan a folder"],
      ["newTask", "从 Git 仓库建任务", "Create a task from Git"],
      ["device", "这台电脑", "This computer"],
    ];
    for (const [id, zh, english] of shortcuts)
      expect(lookup(en ? english : zh, rows)[0]?.id, english).toBe(id);
    for (const id of [...railKeys, "settings"]) {
      const row = rows.find((item) => item.id === id)!;
      expect(destination(lookup(row.title, rows)[0].id)).toEqual(
        destination(id),
      );
    }
  }
});

it("routes every related button to the catalogue target under each grant combination", async () => {
  const primary: Record<string, string> = {
    overview: "trees",
    tools: "model",
    tasks: "newTask",
    policies: "restore",
  };
  const handler = vi.fn();
  window.addEventListener("deck-go", handler);
  try {
    for (const grants of [
      { hub:true, configuration:true, terminal:true, budget:true },
      independent,
      { hub: true, budget: false, terminal: false },
      { hub: true, budget: true, terminal: false },
    ]) {
      const global = { provide: { deckGrants: ref(grants) } };
      const allowed = features.filter((f) => accessible(f, grants));
      for (const [page, links] of Object.entries(related)) {
        const panel = mount(RelatedFeatures, { props: { page }, global });
        const expected = links.filter(
          (id) => primary[page] !== id && allowed.some((f) => f.id === id),
        );
        const buttons = panel.findAll("button");
        expect(buttons.length, page).toBe(expected.length);
        for (const [index, button] of buttons.entries()) {
          handler.mockClear();
          const title = button.get("span").element.firstChild!.textContent!;
          const id = lookup(title, allowed)[0].id;
          expect(id).toBe(expected[index]);
          await button.trigger("click");
          expect(handler).toHaveBeenCalledTimes(1);
          expect(destination(handler.mock.calls[0][0].detail)).toEqual(
            destination(id),
          );
        }
        panel.unmount();
      }
    }
  } finally {
    window.removeEventListener("deck-go", handler);
  }
});

it("opens the same destination from the directory and recent results, ignoring stale IDs", async () => {
  const grants = ref({hub:true,configuration:true,budget:true,terminal:true});
  const global = { provide: { deckGrants: grants } };
  const rows = features.filter((f) => f.g && accessible(f, grants.value));
  const directory = mount(FeatureDirectory, {global});
  const buttons = directory.findAll(".catalog-list button");
  expect(buttons.length).toBe(rows.length);
  const proto = HTMLDialogElement.prototype;
  const show = Object.getOwnPropertyDescriptor(proto, "showModal");
  const close = Object.getOwnPropertyDescriptor(proto, "close");
  try {
    Object.defineProperty(proto, "showModal", {
      configurable: true,
      value: vi.fn(),
    });
    Object.defineProperty(proto, "close", {
      configurable: true,
      value: vi.fn(),
    });
    for (const [i, button] of buttons.entries()) {
      const id = lookup(button.get("strong").text(), rows)[0].id;
      await button.trigger("click");
      expect(directory.emitted("go")![i]).toEqual([id]);
      const finder = mount(FeatureFinder, {
        global, props: { recent: ["retired-id", id] },
      });
      const option = finder.findAll("[role=option]")[0];
      expect(option.attributes("data-id")).toBe(id);
      await option.trigger("click");
      expect(finder.emitted("pick")![0]).toEqual([
        featureId(destination(id)!.page),
      ]);
      finder.unmount();
    }
    const stale = mount(FeatureFinder, {global, props: {recent: ["budget"]}});
    const option = stale.get('[data-id="budget"]');
    const button = directory.get('[data-id="budget"]');
    const before = directory.emitted("go")!.length;
    grants.value.budget = false;
    // Both elements still exist until the next render.
    option.element.dispatchEvent(new MouseEvent("click"));
    button.element.dispatchEvent(new MouseEvent("click"));
    expect(stale.emitted("pick")).toBeUndefined();
    expect(directory.emitted("go")).toHaveLength(before);
    await stale.vm.$nextTick();
    expect(stale.find('[data-id="budget"]').exists()).toBe(false);
    stale.unmount();
  } finally {
    directory.unmount();
    if (show) Object.defineProperty(proto, "showModal", show);
    else Reflect.deleteProperty(proto, "showModal");
    if (close) Object.defineProperty(proto, "close", close);
    else Reflect.deleteProperty(proto, "close");
  }
});
