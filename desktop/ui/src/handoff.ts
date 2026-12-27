import { invoke } from "@tauri-apps/api/core";
export type Receipt = {
  event_id: string;
  type: "handoff";
  target_ref: string;
  expires_at: number;
  status:
    "preview" | "copied" | "requested" | "target" | "received" | "unknown";
};
const seen = new Map<string, number>();
const uuid = /^[a-f0-9]{8}-(?:[a-f0-9]{4}-){3}[a-f0-9]{12}$/i;
export function pointer(p?: { project_id: string; ticket_id: string }) {
  if (!p || !uuid.test(p.project_id) || !uuid.test(p.ticket_id)) return "";
  return JSON.stringify({ project_id: p.project_id, ticket_id: p.ticket_id });
}
export function consume(e: Receipt, execution: string, now = Date.now()) {
  if (
    e.type !== "handoff" ||
    !uuid.test(e.event_id) ||
    !uuid.test(execution) ||
    e.target_ref !== execution ||
    !Number.isSafeInteger(e.expires_at) ||
    e.expires_at <= now ||
    e.expires_at > now + 6000 ||
    !["copied", "received"].includes(e.status)
  )
    return false;
  for (const [id, until] of seen) if (until <= now) seen.delete(id);
  if (seen.has(e.event_id) || seen.size >= 128) return false;
  seen.set(e.event_id, e.expires_at);
  return true;
}
export function animate(e: Receipt, execution: string) {
  if (!consume(e, execution)) return;
  try {
    if (localStorage.getItem("waza.disabled") === "yes") return;
    void invoke("waza_fire", {
      event: {
        id: e.event_id,
        issued: e.expires_at - 6000,
        origin: "deck",
        anchor: [0.72, 0.3],
        target: null,
        muted: localStorage.getItem("waza.muted") !== "no",
        custom: false,
      },
    }).catch(() => {});
  } catch {
    /* Animation preferences never determine receipt state. */
  }
}
