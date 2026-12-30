// @vitest-environment jsdom
import { it, expect, vi, afterEach } from "vitest";
import { ref, nextTick } from "vue";
import { mount } from "@vue/test-utils";
import { byLocale, accessible, independent } from "../src/catalogue";
import { destination, workspacePages, featureId } from "../src/deckNavigation";
import { setLanguage } from "../src/i18n";
import Finder from "../src/FeatureFinder.vue";
import Directory from "../src/FeatureDirectory.vue";
function replaceMethod(
  target: object,
  key: string,
  value: (...args: never[]) => void,
) {
  const descriptor = Object.getOwnPropertyDescriptor(target, key);
  Object.defineProperty(target, key, { configurable: true, value });
  return () => {
    if (descriptor) Object.defineProperty(target, key, descriptor);
    else Reflect.deleteProperty(target, key);
  };
}
const restore: (() => void)[] = [];
afterEach(() => {
  for (const reset of restore.splice(0)) reset();
  setLanguage("zh-CN");
});
for (const lang of ["zh-CN", "en-US"] as const)
  it(
    "desktop directory and title search • " + lang,
    async () => {
      restore.push(
        replaceMethod(
          HTMLDialogElement.prototype,
          "showModal",
          function (this: HTMLDialogElement) {
            this.open = true;
          },
        ),
        replaceMethod(
          HTMLDialogElement.prototype,
          "close",
          function (this: HTMLDialogElement) {
            this.open = false;
          },
        ),
        replaceMethod(HTMLElement.prototype, "scrollTo", vi.fn()),
        replaceMethod(HTMLElement.prototype, "scrollIntoView", vi.fn()),
      );
      setLanguage(lang);
      const all = {
        hub: true,
        budget: true,
        terminal: true,
        configuration: true,
      };
      const grants = ref(all);
      const global = { provide: { deckGrants: grants } };
      const d = mount(Directory, { global });
      const s = mount(Finder, { global, props: { recent: [] } });
      const input = s.get("input");
      const list = byLocale(lang === "en-US").filter((f) => f.g);
      for (const full of [false, true]) {
        grants.value = full ? all : { ...all, hub: false };
        await nextTick();
        const allowed = list.filter((f) => full || accessible(f, independent));
        expect(allowed.length).toBe(full ? 43 : 40);
        expect(d.findAll(".catalog-list button")).toHaveLength(allowed.length);
        expect(d.findAll("section")).toHaveLength(7);
        for (const f of allowed) {
          const row = d.get('button[data-id="' + f.id + '"]');
          expect(row.text()).toContain(f.title);
          await row.trigger("click");
          const a = String(d.emitted("go")!.at(-1)![0]);
          await input.setValue(f.title);
          expect(input.attributes("aria-activedescendant")).toBe(
            "result-" + f.id,
          );
          expect(
            s
              .get('[aria-selected="true"][role="option"]')
              .attributes("data-id"),
          ).toBe(f.id);
          await input.trigger("keydown", { key: "Enter" });
          const b = String(s.emitted("pick")!.at(-1)![0]);
          expect(a).toBe(f.id);
          expect(b).toBe(a);
          const page = destination(b)!.page;
          expect(featureId(page)).toBe(f.id);
          expect(workspacePages.some((p) => p === page)).toBe(f.workspace);
        }
      }
      for (const [id, key] of [
        ["hub", "configuration"],
        ["terminal", "terminal"],
        ["budget", "budget"],
      ] as const) {
        grants.value = all;
        await input.setValue(list.find((x) => x.id === id)!.title);
        await nextTick();
        expect(input.attributes("aria-activedescendant")).toBe("result-" + id);
        grants.value = { ...all, [key]: false };
        await nextTick();
        expect(s.find('[data-id="' + id + '"]').exists()).toBe(false);
        expect(d.find('[data-id="' + id + '"]').exists()).toBe(false);
        expect(d.findAll(".catalog-list button")).toHaveLength(42);
      }
      grants.value = { ...all, hub: false };
      await nextTick();
      expect(d.findAll(".catalog-list button")).toHaveLength(40);
      s.unmount();
      d.unmount();
    },
    20000,
  );
