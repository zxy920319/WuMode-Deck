<script setup lang="ts">
import { ref, watch, onBeforeUnmount } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { tr, language } from "./messages";
type Recap = {
  repo: string;
  project: string;
  branch: string;
  checked: number;
  delivery: boolean;
  decisions?: {
    snapshot: string;
    items: {
      title: string;
      id: string;
      revision: string;
      updated: string;
      replacedBy: string[];
    }[];
  };
  changes: {
    pr: number;
    url: string;
    commit: string;
    at: string;
    tickets: {
      key: string;
      id: string;
      units: {
        product: string;
        environment: string;
        state: string;
        at: number;
        version: string;
        stale: boolean;
      }[];
    }[];
  }[];
};
const props = defineProps<{
  projectId: string;
  trees: { github: string; branch?: string; head?: string }[];
}>();
defineEmits<{
  open: [url: string];
  board: [project: string, ticket: string];
}>();
const data = ref<Recap>(),
  busy = ref(false),
  failed = ref(false);
let seq = 0,
  timer: ReturnType<typeof setTimeout>;
function clear() {
  seq++;
  busy.value = false;
  data.value = undefined;
  failed.value = false;
  clearTimeout(timer);
}
function hide() {
  if (document.hidden) clear();
}
document.addEventListener("visibilitychange", hide);
watch(() => props.projectId, clear);
onBeforeUnmount(() => {
  clear();
  document.removeEventListener("visibilitychange", hide);
});
async function load() {
  clear();
  busy.value = true;
  const id = seq;
  try {
    const result = await invoke<Recap>("token_meter", {
      request: { action: "project_recap", project: props.projectId },
    });
    if (id !== seq) return;
    if (result?.project !== props.projectId) throw Error();
    data.value = result;
    timer = setTimeout(clear, 60000);
  } catch {
    if (id === seq) failed.value = true;
  } finally {
    if (id === seq) busy.value = false;
  }
}
const date = (v: number) =>
  v ? new Date(v * 1000).toLocaleString(language()) : "—";
</script>
<template>
  <details
    class="recap"
    @toggle="($event.target as HTMLDetailsElement).open || clear()"
  >
    <summary>{{ tr("项目决定与交付") }}</summary>
    <button :disabled="busy" @click="load">{{ tr("核对项目来源") }}</button>
    <p v-if="failed">{{ tr("当前项目没有可复核的读取连接。") }}</p>
    <template v-if="data">
      <p>
        <b>{{ data.repo }} → {{ data.branch }}</b> · {{ date(data.checked) }}
      </p>
      <p
        v-for="(tree, i) in trees.filter((t) => t.github === data?.repo)"
        :key="i"
      >
        {{ tr("本机 HEAD") }} · {{ tree.branch || "—" }} ·
        {{ tree.head?.slice(0, 12) || "—" }}
      </p>
      <p v-if="!trees.some((t) => t.github === data?.repo)">
        {{ tr("本机 HEAD") }} · {{ tr("未知") }}
      </p>
      <p v-if="!data.decisions?.items.length">{{ tr("暂无可核验决定") }}</p>
      <template v-else>
        <p>Memory · {{ data.decisions.snapshot }}</p>
        <p v-for="r in data.decisions.items" :key="r.id">
          <b>{{ r.title }}</b> · {{ r.id }} · {{ r.revision }} {{ r.updated
          }}<br />{{
            r.replacedBy.length
              ? tr("替代者 {0}", r.replacedBy.join(" / "))
              : tr("未见明确替代记录")
          }}
        </p>
      </template>
      <p>
        {{
          tr(
            "按 PR 编号倒序。合并与交付分列，运行状态仅依据当前环境的验证记录。",
          )
        }}
      </p>
      <p v-if="!data.delivery">{{ tr("暂无可核验交付") }}</p>
      <p v-if="!data.changes.length">{{ tr("暂无可核验变更") }}</p>
      <article v-for="c in data.changes" :key="c.url">
        <button @click="$emit('open', c.url)">
          PR #{{ c.pr }} · {{ c.commit.slice(0, 12) }}
        </button>
        {{ tr("已合并") }}
        {{ c.at ? new Date(c.at).toLocaleString(language()) : "" }}
        <span v-if="!c.tickets.length">
          · {{ tr("暂无已核实的工单关联") }}</span
        >
        <div v-for="t in c.tickets" :key="t.id">
          <button @click="$emit('board', data.project, t.id)">
            {{ t.key }}
          </button>
          <span v-if="!t.units.length">{{ tr("构建与运行未知") }}</span>
          <p v-for="u in t.units" :key="u.product">
            {{ u.product }} · {{ u.environment }} · {{ u.version }} ·
            {{ tr(u.state) }} · {{ date(u.at) }}
            {{ u.stale ? tr("证据过期") : "" }}
          </p>
        </div>
      </article>
    </template>
  </details>
</template>
<style scoped>
.recap {
  margin-block: 10px;
  overflow-wrap: anywhere;
}
summary {
  font-weight: 600;
  cursor: pointer;
}
article {
  padding-block: 7px;
  border-top: 1px solid #8794ab55;
}
button {
  margin: 4px 6px 4px 0;
  white-space: normal;
}
</style>
