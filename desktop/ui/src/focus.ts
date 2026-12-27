import { nextTick } from "vue";

// A disabled or removed control can leave Chromium's focus on the document.
// Only repair that gap. Never displace a control chosen while an operation ran.
export async function restoreFocus(target: () => HTMLElement | undefined) {
  await nextTick();
  // The disabled element can still be active until the next rendering step.
  const active = document.activeElement;
  if (!document.hidden && (active === document.body || active?.matches(":disabled")))
    target()?.focus();
}
