import { computed, inject, ref, watch, type Ref } from "vue";
import { taskSnapshot } from "./taskSnapshot";
import { useInventory } from "./inventory";
import { useDevelopment } from "./development";
import { tr, language } from "./messages";

export const needs = (phase: string) =>
  ["review", "change_review", "unknown", "stopped_pending"].includes(phase);

export function useTaskCounts(clock: Ref<number>) {
  const inventory = useInventory();
  const dev = useDevelopment();
  const hubConfigured = inject<Ref<boolean>>("hubConfigured", ref(true));
  watch(hubConfigured, enabled => {
    if (!enabled) dev.clear();
  }, { immediate: true });
  const current = computed(() => {
    const cards = taskSnapshot(inventory, Math.max(Date.now(), clock.value));
    if (!cards) return null;
    return [...cards].filter(([, p]) =>
      !["declined", "withdrawn", "stopped", "proposed", "applied"].includes(p));
  });
  const localRows = (pending: boolean) =>
    current.value?.filter(([, p]) => needs(p) === pending);
  const known = computed(() => !!dev.checkedAt && !dev.error && !dev.busy);
  function label(pending: boolean) {
    const rows = localRows(pending);
    const local = rows ? tr("本机 {0} 项", rows.length) : tr("本机未核对");
    if (!hubConfigured.value) return local;
    const remote = known.value ? tr("Hub {0} 项", pending ? dev.pending.length : dev.active.length)
      : dev.busy ? tr("Hub 核对中") : tr("Hub 未核对");
    return [local, remote].join(" · ");
  }
  const last = computed(() => {
    const time = (ms: number) => new Date(ms).toLocaleString(language());
    return [
      !current.value && inventory.lastSnapshotAt ? tr("本机上次读取 {0}", time(inventory.lastSnapshotAt)) : "",
      hubConfigured.value && !known.value && dev.checkedAt ? tr("Hub 任务记录上次读取 {0}", time(dev.checkedAt)) : "",
    ].filter(Boolean).join(" · ");
  });
  return { hubConfigured, current, localRows, label, last, known };
}
