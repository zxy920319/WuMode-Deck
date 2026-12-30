<script setup lang="ts">
import { invoke } from "@tauri-apps/api/core";
import { computed, ref, watch, onBeforeUnmount } from "vue";
import { tr } from "./messages";
const props = defineProps<{
  project: string;
  ticket?: string;
  route?: string;
  browse?: { revision: number; index: number };
}>();
type Brief = {
  project_id: string;
  ticket_id?: string;
  ticket_key?: string;
  task_version?: number;
  title?: string;
  goal?: string;
  objective?: { outcome?: string };
  inherited_goal?: { text?: string };
  instruction_revision?: string;
  guidance?: {
    status: string;
    rules: {
      decision: string;
      value: string;
      exception?: string;
      scope: string;
      source: number;
    }[];
    sources: {
      document_id: string;
      source_project?: string;
      revision: number;
      kind: string;
      spaces?: string[];
      fixed?: boolean;
    }[];
    shared_charter?: { status: string; document_id?: string; commit?: string };
  };
  requirements?: { kind: string; version: number; id: string }[];
  gaps: string[];
};
const value = ref<Brief>(),
  busy = ref(false),
  failed = ref(false);
const shared = computed(() => {
  const ref = value.value?.guidance?.shared_charter;
  if (ref?.status === "unconfigured") return null;
  if (
    ref?.status === "verified" &&
    /^reference:(wumode|witchup)-collaboration$/.test(ref.document_id ?? "") &&
    /^[a-f0-9]{40}$/i.test(ref.commit ?? "")
  )
    return ref;
  return undefined;
});
const remaining = computed(() => {
  const sources = value.value?.guidance?.sources ?? [];
  return value.value?.requirements?.filter(
    (r) =>
      !sources.some(
        (s) =>
          s.document_id === r.id &&
          s.revision === r.version &&
          ((r.kind === "instruction" && s.kind === "instruction") ||
            (r.kind === "principle" && s.kind.startsWith("charter."))),
      ),
  );
});
let generation = 0,
  timer: ReturnType<typeof setTimeout>;
function clear() {
  generation++;
  clearTimeout(timer);
  busy.value = false;
  failed.value = false;
  value.value = undefined;
}
watch(
  () => [
    props.project,
    props.ticket,
    props.route,
    props.browse?.revision,
    props.browse?.index,
  ],
  clear,
  {
    flush: "sync",
  },
);
window.addEventListener("offline", clear);
window.addEventListener("blur", clear);
document.addEventListener("visibilitychange", clear);
onBeforeUnmount(() => {
  clear();
  window.removeEventListener("offline", clear);
  window.removeEventListener("blur", clear);
  document.removeEventListener("visibilitychange", clear);
});
async function check() {
  clear();
  busy.value = true;
  const id = generation;
  try {
    const result = await invoke<Brief>("deck_project_brief", {
      project: props.project,
      ticket: props.ticket ?? null,
      browse: props.browse ?? null,
    });
    if (id !== generation) return;
    if (
      result?.project_id !== props.project ||
      result.ticket_id !== props.ticket ||
      !Array.isArray(result.gaps)
    )
      throw Error();
    value.value = result;
    timer = setTimeout(clear, 30000);
  } catch {
    if (generation === id) failed.value = true;
  } finally {
    if (generation === id) busy.value = false;
  }
}
</script>
<template>
  <section class="project-brief" @keydown.esc.stop="clear">
    <button class="wu-link" :disabled="busy" @click="check">
      {{
        tr(
          busy ? "正在核对协作依据…" : ticket ? "核对工单依据" : "核对项目依据",
        )
      }}
    </button>
    <p v-if="failed" role="status">
      {{ tr("无法读取当前依据。请核对所选项目、连接、权限和客户端版本。") }}
    </p>
    <template v-if="value">
      <button class="wu-link" @click="clear">{{ tr("收起") }}</button>
      <p v-if="ticket">
        {{ value.ticket_key }} · {{ value.title }} · v{{ value.task_version
        }}<br />{{
          tr("请按原执行核对归属和回执。Deck 托管时不要重复认领、发送或交付。")
        }}
      </p>
      <p>
        {{ tr("当前目标") }} ·
        {{
          value.objective?.outcome ||
          value.inherited_goal?.text ||
          value.goal ||
          tr("目标未确认，可前往 Hub 补充。")
        }}
      </p>
      <p
        v-if="
          ticket &&
          value.goal &&
          (value.objective?.outcome || value.inherited_goal?.text)
        "
      >
        {{ value.goal }}
      </p>
      <p
        v-if="!value.guidance || value.guidance.status === 'conflict'"
        class="wu-warn"
      >
        {{ tr("规则缺失或冲突，请先核对 Hub 已发布的版本。") }}
      </p>
      <ul v-else-if="value.guidance.rules?.length">
        <li v-for="(rule, i) in value.guidance.rules" :key="i">
          {{ rule.decision }} · {{ rule.scope }} · {{ rule.value }}
          <span v-if="rule.exception"
            >({{ tr("例外") }} · {{ rule.exception }})</span
          >
          [{{ rule.source + 1 }}]
        </li>
      </ul>
      <p v-if="shared === undefined" role="status">
        {{
          tr("暂时无法核对共享宪章。请检查权限、连接和客户端版本后重新核对。")
        }}
      </p>
      <details>
        <summary>
          {{ tr("来源版本与待核对项") }} · {{ value.gaps.length }}
        </summary>
        <p v-if="shared">
          {{ tr("共享宪章") }} · {{ shared.document_id }} · {{ shared.commit }}
        </p>
        <p v-else-if="shared === null">{{ tr("未配置共享宪章。") }}</p>
        <p
          v-if="
            value.instruction_revision &&
            !value.guidance?.sources?.some(
              (s) =>
                s.kind === 'instruction' &&
                String(s.revision) === value?.instruction_revision,
            )
          "
        >
          Instructions · {{ value.instruction_revision }}
        </p>
        <p v-for="(s, i) in value.guidance?.sources" :key="i">
          [{{ i + 1 }}] {{ s.kind }} · {{ s.document_id }} · v{{ s.revision }}
          <span v-if="s.fixed"> · {{ tr("固定修订") }}</span>
          <span v-if="s.spaces?.length">
            · {{ tr("跟随发布") }} · {{ s.spaces.join(", ") }}</span
          >
          <span v-if="s.source_project && s.source_project !== project">
            · {{ s.source_project }}</span
          >
        </p>
        <p v-for="r in remaining" :key="r.id">
          {{ r.kind }} · {{ r.id }} · v{{ r.version }}
        </p>
        <p v-for="(gap, i) in value.gaps" :key="i">{{ gap }}</p>
      </details>
    </template>
  </section>
</template>
<style scoped>
.project-brief {
  font-size: 13px;
  overflow-wrap: anywhere;
  line-height: 1.55;
  min-width: 0;
}
.project-brief p {
  margin: 5px 0;
}
summary {
  cursor: pointer;
  color: var(--wu-muted);
}
button + button {
  margin-inline-start: 12px;
}
ul {
  padding-inline-start: 20px;
}
</style>
