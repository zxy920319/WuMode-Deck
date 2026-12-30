// An action token can rotate on refresh. Keep the token for opening the
// source, but count a request only once across presentations of that event.
type Identity = { request?: string; ref?: string };
export function objectKey(item: Identity) {
  return item.request ? "request:" + item.request : item.ref ? "ref:" + item.ref : "";
}
export function decisionKey(entry: {
  token: string; targets: Identity[]; reason: string; preview?: string;
}) {
  const id = entry.targets.length === 1 && objectKey(entry.targets[0]);
  if (!id || entry.preview) return "token:" + entry.token;
  if (["等待你答复", "委托等待答复"].includes(entry.reason)) return "reply:" + id;
  if (entry.reason === "等待你审批") return "approval:" + id;
  return "token:" + entry.token;
}

type Activity = Identity & {
  ref: string; time: number; state: string; waitingFor?: string;
  localPhase?: string; expiry?: number; pendingReceipt?: boolean;
};
export function attentionKind(r: Activity, now: number) {
  if (r.pendingReceipt || r.state === "expired" ||
      (r.state !== "ended" && r.expiry && r.expiry <= now)) return "check";
  if (r.state !== "waiting") return "activity";
  if (r.waitingFor === "user" || r.localPhase === "needs_input") return "reply";
  if (r.waitingFor === "approval") return "approval";
  return "check";
}
export function latestByObject<T extends Activity>(items: T[]) {
  const latest = new Map<string,T>();
  for (const item of items) {
    const key = objectKey(item);
    const previous = latest.get(key);
    if (!previous || previous.time < item.time) latest.set(key, item);
  }
  return latest;
}
export function taskBreakdown(local: [string,string][] | undefined,
  remote: { request: string; phase: string }[] | undefined) {
  const here = new Set(local?.filter(([,p])=>p==="review" || p==="change_review").map(([id])=>id));
  const replies = new Set(remote?.filter(r=>r.phase==="needs_input" && !here.has(r.request)).map(r=>r.request));
  return { here: local ? here.size : "—", replies: remote ? replies.size : "—" };
}
