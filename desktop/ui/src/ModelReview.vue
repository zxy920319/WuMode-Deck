<script setup lang="ts">
import { tr, displayMessage, language } from "./messages";
import Activity from "./Activity.vue";
import Publishers from "./Publishers.vue";
import WeightActions from "./WeightActions.vue";
import { ref, watch, onBeforeUnmount, onMounted } from "vue";
import {useTrial} from "./trial";
import WorkflowTrial from "./WorkflowTrial.vue";
const trial=useTrial();
const keep=ref(false);
import { invoke } from "@tauri-apps/api/core";
const emit = defineEmits<{ rescan: [] }>();
const props = withDefaults(defineProps<{
  id: number;
  ranges?: string[];
  partial?: boolean;
  contentCheck?: boolean | null;
  shortcuts?: boolean;
  files: { entry: number; path: string; category: string }[];
}>(), { contentCheck: null });
type Card = { alternative: string; note: string; source: string };
type Detail = {
  precision: string | null;
  note: string | null;
  candidate: Card | null;
};
type Link = {
  document?: number;
  graph: number;
  node: number;
  matches: string[];
  downstream: number[];
};
const kind = ref("workflow"),
  info = ref(""),
  content = ref(""),
  note = ref(""),
  entry = ref(0),
  detail = ref<Detail>(),
  links = ref<Link[]>([]),
  busy = ref(false);
const t = (zh: string, en: string) => language() === "en-US" ? en : zh;
const panel = ref<HTMLDetailsElement>();
function choose(value: string) {
  if (busy.value) return;
  if (kind.value !== value) reset();
  kind.value = value;
  if (panel.value) panel.value.open = true;
}
onMounted(()=>{
  const review=trial.review;
  if (!props.shortcuts || !review || !trial.returning)return;
  keep.value=!!review.input;
  if(review.id===props.id) links.value=review.rows;
  else if(review.input)content.value=review.input;
  else return;
  choose("workflow");
});
function forgetOldResult(){
  links.value=[];
  trial.review=undefined;
}
function forget(){
  trial.review=undefined;
  trial.returning=false;
  keep.value=false;
  reset();
}
function rescan(){
  trial.returning=true;
  emit("rescan");
}
let turn = 0;
function reset() {
  ++turn;
  busy.value = false;
  content.value = "";
  note.value = "";
  entry.value = 0;
  detail.value = undefined;
  links.value = [];
  info.value = "";
}
watch(() => props.id, reset, { flush: "sync" });
async function workflows(id: number) {
  const inputs = content.value.split(/^[ \t]*---[ \t]*\r?$/m, 9);
  if (
    inputs.length > 8 ||
    new TextEncoder().encode(content.value).length > 1048576
  ) {
    info.value = "最多 8 份工作流，总计不超过 1 MiB。";
    return;
  }
  const combined: Link[] = [];
  const failed: number[] = [];
  const empty: number[] = [];
  for (const [index, input] of inputs.entries()) {
    if (turn !== id) return;
    try {
      if (!input.trim()) throw new Error();
      const rows = await invoke<Link[]>("model_review", {
        id: props.id,
        request: { kind: "workflow", input: input.trim() },
      });
      if (turn !== id) return;
      if (rows.length === 0) empty.push(index + 1);
      if (combined.length + rows.length > 1024) {
        info.value = "依赖超过 1024 条，请分批核对。";
        return;
      }
      for (const row of rows) combined.push({ ...row, document: index + 1 });
    } catch {
      if (turn !== id) return;
      failed.push(index + 1);
    }
  }
  links.value = combined;
  if(props.shortcuts && combined.length){
    trial.review={id:props.id,rows:combined,incomplete:!!(failed.length || empty.length || props.partial || inputs.length!==1),
      input:keep.value ? content.value : undefined};
    trial.returning=true;
  }
  if (!failed.length) content.value = "";
  info.value = [
    failed.length
      ? "未能核对第 " + failed.join("、") + " 份，请检查格式和扫描状态。"
      : "",
    empty.length ? "第 " + empty.join("、") + " 份未识别到模型依赖。" : "",
  ].join("");
}
async function run(action: string) {
  if (busy.value) return;
  const id = ++turn;
  const request =
    action === "read"
      ? { kind: action, entry: entry.value }
      : action === "note"
        ? { kind: action, entry: entry.value, input: note.value }
        : { kind: action, input: content.value };
  busy.value = true;
  info.value = "";
  links.value = [];
  if (action === "read") {
    detail.value = undefined;
    note.value = "";
  }
  try {
    if (action === "workflow") {
      if(props.shortcuts)trial.review=undefined;
      return await workflows(id);
    }
    const result = await invoke<boolean | Detail>("model_review", {
      id: props.id,
      request,
    });
    if (turn !== id) return;
    if (typeof result === "boolean") {
      if (!result) {
        info.value = "已取消";
        return;
      }
      info.value =
        action === "catalog" ? "建议目录已替换" : "本机实测记录已更新";
      content.value = "";
    } else {
      detail.value = result;
      note.value = result.note ?? "";
    }
  } catch {
    if (turn === id)
      info.value = "未能确认结果，请核对输入格式、大小和扫描状态。";
  } finally {
    if (turn === id) busy.value = false;
  }
}
function hide() {
  if (document.hidden) reset();
}
document.addEventListener("visibilitychange", hide);
onBeforeUnmount(() => {
  reset();
  document.removeEventListener("visibilitychange", hide);
});
</script>
<template>
  <div v-if="shortcuts" class="shortcuts">
    <button v-for="(label, value) in {workflow: tr('核对工作流依赖'), weight: tr('独立权重'), read: tr('查看建议与记录实测'), publishers: tr('公开发布者目录')}"
      :key="value" class="outline" :disabled="busy" :data-review-kind="value"
      @click="choose(value)">{{ label }}</button>
  </div>
  <p v-if="shortcuts">{{ t("停用前须启用内容检测并复扫。仅可管理根目录独立权重，分片和组件请回原软件。","Rescan with content checks before disabling. Only standalone weights at the root qualify. Manage shards and components in the original app.") }}</p>
  <details ref="panel" :data-ux="shortcuts ? 'workflow' : undefined" @toggle="!($event.target as HTMLDetailsElement).open && reset()">
    <summary>{{ tr('模型依赖、建议和实测') }}</summary>
    <p>{{ tr('仅在本机处理。请勿粘贴密钥或私人提示词。') }}</p>
    <select
      :aria-label="tr('分析方式')"
      v-model="kind"
      @change="reset()"
      :disabled="busy"
    >
      <option value="workflow">{{ tr('核对工作流依赖') }}</option>
      <option value="catalog">{{ tr('替换本机建议目录') }}</option>
      <option value="activity">{{ tr('文件占用历史') }}</option>
      <option value="publishers">{{ tr('公开发布者目录') }}</option>
      <option value="weight">{{ tr('独立模型管理') }}</option>
      <option value="read">{{ tr('查看建议与记录实测') }}</option>
    </select>
    <Activity v-if="kind === 'activity'" :files="files" :id="id" />
    <Publishers v-else-if="kind === 'publishers'" />
    <p v-else-if="kind === 'weight' && contentCheck === false">{{ t('本次扫描没有启用内容检测。请对独立权重目录启用内容检测后重新扫描。', 'Content checks were off. Rescan the standalone weight folder with content checks enabled.') }}</p>
    <WeightActions v-else-if="kind === 'weight'" :id="id" :files="files" />
    <template v-else-if="kind === 'read'">
      <p v-if="!files.some(f => f.category === 'model')">{{ t('本页没有完整模型候选，请换页或调整搜索。', 'No complete model candidates on this page. Change pages or adjust your search.') }}</p>
      <select
        data-model
        :aria-label="tr('本页模型')"
        v-model="entry"
        :disabled="busy"
        @change="entry && run('read')"
      >
        <option disabled :value="0">{{ tr('选择本页的完整模型候选') }}</option>
        <option
          v-for="file in files.filter((f) => f.category === 'model')"
          :value="file.entry"
          :key="file.entry"
        >
          {{ file.path }}
        </option>
      </select>
      <template v-if="detail">
        <p>{{ tr('文件名标注精度 {0} · 未验证权重', detail.precision || tr('未知')) }}</p>
        <p v-if="detail.candidate">{{ tr(' 按文件名匹配，仅供参考 · {0} · {1} · {2}', displayMessage(detail.candidate.alternative), displayMessage(detail.candidate.note), detail.candidate.source) }}
        </p>
        <p v-else>{{ tr('本机建议目录无同名候选') }}</p>
        <label
          >{{ tr('实测记录 · 仅在本机加密保存，留空保存可清除 ') }}<textarea
            :aria-label="tr('实测记录')"
            v-model="note"
            :disabled="busy"
            maxlength="1024"
            :placeholder="tr('同一工作流的显存峰值、用时、效果和兼容性')"
          />
        </label>
        <button class="outline" data-note :disabled="busy" @click="run('note')">
          {{ note.trim() ? tr('保存实测') : tr('清除实测') }}
        </button>
      </template>
    </template>
    <template v-else>
      <p v-if="kind === 'workflow'">{{ tr(' 粘贴工作流 JSON，每两份之间用单独一行 --- 分隔。最多 8 份，共 1 MiB。只核对当前扫描候选，不会执行或保存工作流。 ') }}</p>
      <p v-else>{{ tr(' 粘贴 JSON，最多 120000 字节。以文件名为键，每条填写 alternative、note 和 Hugging Face 公开页面 source。确认后替换整个本机目录。 ') }}</p>
      <label v-if="shortcuts && kind==='workflow'">
        <input v-model="keep" type="checkbox" data-keep-workflow @change="!keep && trial.review && (trial.review.input=undefined)" />
        {{ t("在此窗口内存中保留工作流，补扫后可重新核对。不会写入磁盘。","Keep workflow in this window's memory for rechecking after a scan. Never saved to disk.") }}
      </label>
      <textarea
        v-model="content"
        @input="kind==='workflow' && forgetOldResult()"
        :aria-label="tr('粘贴 JSON')"
        :disabled="busy"
        :placeholder="tr('粘贴 JSON')"
        maxlength="1048576"
      />
      <button
        class="outline"
        data-analyze
        :disabled="busy || !content.trim()"
        @click="run(kind)"
      >
        {{ kind === "workflow" ? tr('核对依赖') : tr('检查并替换') }}
      </button>
    </template>
    <p role="status" v-if="busy || info">{{ busy ? tr('正在核对…') : displayMessage(info) }}</p>
    <p v-if="links.some(row => !row.matches.length)" role="status">{{ t('缺少模型的节点','Nodes with missing models') }} · {{ links.filter(row=>!row.matches.length).length }}。{{ t('请按下列节点核对工作流中的权重名称，再扫描包含该权重的目录。', 'Check the weight name at each missing node, then scan the folder containing that weight.') }}</p>
    <div v-if="kind==='workflow' && shortcuts">
      <p>#{{ id }} · {{ ranges?.join(" · ") || t("目录未记录","Folders unavailable") }} {{ partial ? t("（部分结果）","(partial)") : "" }}</p>
      <p>{{ t("仅核对本次扫描的权重文件名，包含已停用项。同名候选需自行确认，未匹配不代表文件不存在。这里不验证插件是否安装。","Filename check within this scan, including disabled weights. Verify candidates. Unmatched files may exist elsewhere. Plugin installation is not checked.") }}</p>
      <button class="outline" type="button" data-rescan :disabled="busy" @click="rescan">{{ t("选择目录补扫","Scan additional folders") }}</button>
    </div>
    <button v-if="shortcuts && trial.review && kind==='workflow'" class="wu-link" @click="forget">{{t("清空本窗口工作流","Forget this workflow")}}</button>
    <WorkflowTrial v-if="shortcuts && links.length" :scan="id" />
    <ul v-if="links.length">
      <li v-for="(row, i) in links" :key="i">{{ tr(' 第 {0} 份 · 图 {1} · 节点 {2} · {3} {4} · 下游 {5}', row.document, row.graph, row.node, row.matches.length > 1 ? tr('同名多路径，待确认') : row.matches.length ? tr('文件名候选') : t('本次未匹配','Unmatched in this scan'), row.matches.join("、"), row.downstream.join("、") || tr('无')) }}
      </li>
    </ul>
  </details>
</template>
<style scoped>
.shortcuts {display:flex;flex-wrap:wrap;gap:8px;margin:12px 0}
details {
  padding: 12px;
  background: #f7f6fb;
  border-radius: 8px;
  overflow-wrap: anywhere;
}
summary {
  cursor: pointer;
  font-weight: 600;
}
select {
  max-width: 100%;
  margin: 12px 8px 0 0;
}
textarea {
  display: block;
  width: 100%;
  min-height: 84px;
  resize: vertical;
  margin: 10px 0;
  padding: 8px;
  border: 1px solid #c8c3d6;
  border-radius: 6px;
}
ul {
  max-height: 300px;
  overflow: auto;
}
</style>
