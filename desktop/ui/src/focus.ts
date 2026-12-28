import { nextTick } from "vue";

// A disabled or removed control can leave Chromium's focus on the document.
// A fast response can also leave the original submit button focused.
// Never displace a different control chosen while an operation ran.
export async function restoreFocus(target: () => HTMLElement | undefined, submit?: HTMLElement) {
  await nextTick();
  // The disabled element can still be active until the next rendering step.
  const active = document.activeElement;
  if (!document.hidden && (active === submit || active === document.body || active?.matches(":disabled")))
    target()?.focus();
}
