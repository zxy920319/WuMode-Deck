export type Review = {
  category: string;
  epoch?: number;
  last_at?: number;
  receipt?: string;
};
export const reasons: Record<string, string> = {
  unknown: "结果不明，先核实原执行，勿重发。",
  approval: "等待审批，请核对原请求。",
  interrupted: "执行已停止，不会自动重启。",
  pending: "回执或租约待核，只补报原执行。",
  checking: "正在核对原回执，请稍后刷新。",
  ready: "已有本机结果。仅已验证的原连接可接续。",
  running: "原进程仍在运行，只需观察。",
  newer: "已有更新的执行，请查看新记录。",
  historical: "授权或记录已过期，需重新核对。",
  recovered: "已自行补齐回执，无需续跑。",
  done: "已有完成记录，无需续跑。",
  recorded: "已记录本机进展，验收需单独核对。",
};
export function reason(r?: Review) {
  if (r?.receipt === "unknown") return reasons.unknown;
  if (r?.receipt === "received") return "原目标已保存票据指针。";
  if (r?.receipt === "target") return "已确认原目标，接收待核。";
  if (r?.receipt === "requested") return "已请求接续，等待确认。";
  return reasons[r?.category ?? "unknown"] ?? reasons.unknown;
}
export function group(r?: Review) {
  if (r?.receipt === "received") return 2;
  if (r?.receipt) return 0;
  if (["running", "checking"].includes(r?.category ?? "")) return 1;
  if (
    ["newer", "done", "recorded", "recovered", "historical"].includes(
      r?.category ?? "",
    )
  )
    return 2;
  return 0;
}
