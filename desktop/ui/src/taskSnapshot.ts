import { onMounted, onUnmounted, ref, watch, type Ref } from "vue";
import type { useInventory } from "./inventory";

// Only the two display clocks stop here. Native task execution is independent.
export function useTaskClock(ms: number, enabled?: Ref<boolean>, onTick?: () => void) {
  const now = ref(Date.now());
  let timer = 0;
  function restart() {
    clearInterval(timer);
    if (document.hidden || enabled?.value === false) return;
    now.value = Date.now();
    timer = window.setInterval(() => {
      now.value = Date.now();
      onTick?.();
    }, ms);
  }
  if (enabled) watch(enabled, restart, { flush: "sync" });
  onMounted(() => {
    document.addEventListener("visibilitychange", restart);
    restart();
  });
  onUnmounted(() => {
    document.removeEventListener("visibilitychange", restart);
    clearInterval(timer);
  });
  return now;
}

// Both views describe only this process's most recent task cards.
export function taskSnapshot(
  inventory: ReturnType<typeof useInventory>,
  now: number,
) {
  const age = now - inventory.lastSnapshotAt;
  if (
    !Number.isFinite(age) ||
    age < 0 ||
    age > 4000 ||
    inventory.stale ||
    inventory.state.failure
  )
    return null;
  const s = inventory.state;
  const cards = [s.proposal, ...(s.batch ?? []).map((b) => b.card)];
  const byRequest = new Map<string, string>();
  for (const card of cards) {
    if (!card) continue;
    if (
      ![
        "checking",
        "waiting",
        "review",
        "starting",
        "running",
        "stopping",
        "reconciling",
        "declined",
        "withdrawn",
        "stopped_pending",
        "stopped",
        "proposed",
        "change_review",
        "applying",
        "applied",
        "unknown",
      ].includes(card.phase)
    )
      return null;
    const old = byRequest.get(card.request);
    if (!card.request || (old && old !== card.phase)) return null;
    byRequest.set(card.request, card.phase);
  }
  return byRequest;
}
