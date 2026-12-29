import type { Proposal } from "./Proposal.vue";
import type { useInventory } from "./inventory";
type Snapshot = ReturnType<typeof useInventory>["state"];
// Count only explicit decision cards. Running work and receipt reconciliation
// have separate lists and must not inflate the workbench queue.
export function unreadable(state: Snapshot) {
  return (
    state.sequence < 0 ||
    !Number.isSafeInteger(state.sequence) ||
    state.failure ||
    state.schedule_error ||
    (state.batch != null &&
      (!Array.isArray(state.batch) ||
        state.batch.some((r) => r.card && r.card.request !== r.request)))
  );
}
export type Row = { card: Proposal; batch: boolean };
export function entries(snapshot: Snapshot) {
  const rows: Row[] = [];
  function append(card?: Proposal | null, batch = false) {
    if (
      card?.request &&
      ["review", "change_review"].includes(card.phase) &&
      !rows.some((r) => r.card.request === card.request)
    ) {
      rows.push({ card, batch });
    }
  }
  append(snapshot.proposal);
  for (const slot of snapshot.batch ?? [])
    if (slot.request === slot.card?.request) append(slot.card, true);
  return rows;
}
