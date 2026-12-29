// @vitest-environment jsdom
import { mount, flushPromises } from "@vue/test-utils";
import { ref } from "vue";
import { expect, it, vi } from "vitest";
import Search from "../src/FunctionSearch.vue";

it("discards deferred opens when the source window becomes inactive", async () => {
  const grant = ref({hub: true, configuration: true, budget: true, terminal: false});
  const go = vi.fn();
  window.addEventListener("deck-go", go);
  const close = HTMLDialogElement.prototype.close;
  HTMLDialogElement.prototype.close = function () { this.open = false; };
  const old = HTMLDialogElement.prototype.showModal;
  HTMLDialogElement.prototype.showModal = function () { this.open = true; };
  const host = mount(Search, {
    attachTo: document.body, props: {active: true}, global: {provide: {deckGrants: grant}},
  });
  try {
    await host.get("button").trigger("click");
    await flushPromises();
    const dialog = document.querySelector("dialog")!;
    expect(dialog.open).toBe(true);
    const option = dialog.querySelector<HTMLElement>("[role=option]")!;
    option.click();
    await host.setProps({active: false});
    await flushPromises();
    expect(go).not.toHaveBeenCalled();
    expect(document.querySelector("dialog[open]")).toBeNull();
  } finally {
    host.unmount();
    HTMLDialogElement.prototype.showModal = old;
    HTMLDialogElement.prototype.close = close;
    window.removeEventListener("deck-go", go);
  }
});
