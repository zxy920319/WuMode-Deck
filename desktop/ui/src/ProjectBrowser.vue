<script setup lang="ts">
import { tr, displayMessage, language } from "./messages";
import { invoke } from "@tauri-apps/api/core";
import { ref, onBeforeUnmount, computed, watch } from "vue";
const emit = defineEmits<{ tasks: []; refresh: [] }>();
const ticket = ref("");
const phases: Record<string, string> = {
  unknown: "执行状态待核实",
  running: "执行中",
  pending: "回执待同步",
  needs_input: "等待答复",
  review: "待审核",
  failed: "执行失败",
  paused: "已暂停",
  retryable: "可手动重试",
  stopped: "已停止",
  done: "工单已完成",
  waiting: "等待中",
  merge: "等待合并",
};
const props = defineProps<{ device: string; origin: string; check?: string; workspace?:boolean; names?:Record<string,string> }>();
type Check = {
  code: string;
  state: string;
  source: string;
  observed_at: number;
  reason: string;
  next_action: string;
};
const states: Record<string, string> = {
  ready: "可用",
  attention: "需处理",
  blocked: "不可用",
  unknown: "待验证",
  not_applicable: "不适用",
};
const labels: Record<string, string> = {
  PROJECT_MATCH: "项目目录",
  TOOL_APPROVED: "开发授权",
  HOOK_WORKING: "Hook 事件",
  CLIENT_COMPATIBLE: "任务组件",
};
const operation = ref("manual"),
  tool = ref("codex");
type Difference = {kind:string; instance:string; check:string; previous:string|null;current:string|null;changed:boolean|null;at:number;baseline:number|null};
const dimensions: Record<string,string> = {version:"已核验版本",path:"PATH 候选顺序",skill:"Skill",mcp:"MCP",plugin:"插件",hook:"Hook 配置",cursor:"Cursor",events:"实例事件"};
const inventory=ref<Record<string,boolean|null>>({});
const stamp=(at:number)=>new Date(at*1000).toLocaleString(language());
type Snapshot = {
  task?: {
    state: string;
    key: string;
    url: string;
    merged?: boolean;
    delivered?: boolean;
    ticketState?: string;
    receipt?: {
      request?: string;
      execution?: string;
      phase: string;
      changed?: boolean;
    };
  };
  readiness?: {
    state: string;
    next: string;
    checks: Check[];
    instances: { instance: string; state: string }[];
    cursorPlan?: string;
    differences?: Difference[];
  };
  state: string;
  receiver?: boolean;
  projects?: string[];
  summary?: {
    name: string;
    project_id: string;
    repository?: { full_name: string; target: string };
  };
  match?: string;
  board?: string;
  partial?: boolean;
  directory?: string;
  candidates?: { id: string; path: string; branch: string }[];
};
const ids = ref<string[]>([]),
  selected = ref(""),
  data = ref<Snapshot>(),
  busy = ref(false);
const diagnostics = ref(false);
const filter = ref("");
const filteredProjects = computed(() => visibleIds.value.filter(id =>
  (props.names?.[id] || id).toLowerCase().includes(filter.value.trim().toLowerCase())));
function chooseProject(id: string) {
  selected.value = id;
  void read("summary");
}
const visibleIds = computed(() => props.workspace ? Object.keys(props.names ?? {}) : ids.value);
watch(visibleIds, current => {
  if (props.workspace && selected.value && !current.includes(selected.value)) forget();
});
function refreshList() {
  if (!props.workspace) return read();
  forget();
  emit("refresh");
}
const errors: Record<string, string> = {
  denied: "当前设备无法访问此项目，请刷新列表并核对设备权限。",
  business_denied: "当前工作区登记无法访问此项目。请在 Hub 的访问管理中核对设备授权。",
  pending: "项目还在同步，请刷新列表。",
  client: "请更新本机 Client 后重新检查。",
  receiver_required: "请先开启本机任务接收，再检查任务执行条件。",
  summary_denied: "这台电脑能看到项目，但 Hub 拒绝了读取项目名称、仓库和协作设置的请求。请在项目看板的设备设置中核对读取权限。",
  changed: "项目或设备已变化，请刷新项目。",
  unpaired: "本机连接已断开。",
  unsupported: "当前 Hub 暂不支持项目摘要，仍可使用项目列表和看板。",
  offline: "暂时无法连接 Hub，项目状态未知。",
  unavailable: "查询暂不可用，请核对本机目录和连接。",
};
let seq = 0,
  expiry: ReturnType<typeof setTimeout>;
function clear() {
  ++seq;
  clearTimeout(expiry);
  busy.value = false;
  data.value = undefined;
}
function forget() {
  diagnostics.value = false;
  filter.value = "";
  clear();
  ids.value = [];
  selected.value = "";
  ticket.value = "";
  operation.value = "manual";
}
function hide() {
  if (document.hidden) forget();
}
document.addEventListener("visibilitychange", hide);
onBeforeUnmount(() => {
  forget();
  document.removeEventListener("visibilitychange", hide);
});
function resetCheck(keep = false) {
  if(keep!==true) inventory.value={};
  if (data.value)
    data.value = { ...data.value, readiness: undefined, task: undefined };
}
const boardFailed = ref(false);
async function openBoard() {
  const id = seq;
  busy.value = true;
  boardFailed.value = false;
  try {
    const list = await invoke<Snapshot>("project_browser", {
      query: {device:props.device, project:selected.value, locate:false}, pick:false, open:"board"
    });
    if(id === seq && !list.projects?.includes(selected.value)) {
      forget();
      data.value = {state:list.state === "listed" ? "denied" : list.state};
    }
  } catch {
    if(id === seq) boardFailed.value = true;
  } finally { if(id === seq) busy.value = false; }
}
async function read(mode = "list", choice?: string) {
  boardFailed.value = false;
  const previous = data.value;
  const target = mode === "task" || mode === "open";
  if (mode === "list" || mode === "summary") {
    diagnostics.value = false;
    inventory.value={};
    ticket.value = "";
    operation.value = "manual";
  }
  clear();
  const id = seq;
  if (mode === "list") selected.value = "";
  if (props.workspace && !selected.value) return;
  busy.value = true;
  const project = selected.value || null;
  try {
    const result = await invoke<Snapshot | null>("project_browser", {
      query: {
        device: props.device,
        project,
        locate: mode === "locate" || (!!props.workspace && mode === "summary" && !!project),
        choice: choice ?? null,
        task: target ? ticket.value.trim().toUpperCase() : null,
        check:
          mode === "check" || target
            ? { operation: operation.value, tool: tool.value, ...(mode==="check" && Object.keys(inventory.value).length ? {inventory: inventory.value} : {}) }
            : null,
      },
      pick: mode === "pick",
      open: mode === "open" ? previous?.task?.state : null,
    });
    if (id !== seq) return;
    const value = result ?? previous;
    if (!value) return;
    if (props.workspace && (value.state === "business_denied" || value.state === "changed" ||
        value.state === "denied")) emit("refresh");
    ids.value = value.projects ?? [];
    if (!ids.value.includes(selected.value)) selected.value = "";
    data.value = value;
  } catch {
    if (id === seq) {
      ids.value = [];
      selected.value = "";
      data.value = { state: "unavailable" };
    }
  } finally {
    if (id === seq) {
      busy.value = false;
      expiry = setTimeout(forget, 60000);
    }
  }
}
</script>
<template>
  <section class="wu-panel project-browser" :aria-label="tr('Hub 项目')">
    <div class="project-toolbar">
      <strong>{{ tr('Hub 项目') }}</strong>
      <button class="wu-link" :disabled="busy" @click="refreshList">
        {{ workspace || ids.length ? tr('刷新列表') : tr('查看项目') }}
      </button>
    </div>
    <div :class="{ 'project-split': workspace }">
      <div v-if="workspace" class="project-rail">
        <input v-if="visibleIds.length > 6" v-model="filter" type="search" :aria-label="tr('搜索项目')" :placeholder="tr('搜索项目')" />
        <div class="project-list">
          <button v-for="id in filteredProjects" :key="id" :aria-pressed="selected === id" @click="chooseProject(id)">
            {{ names?.[id] || id }}
          </button>
          <p v-if="!filteredProjects.length">{{ tr('没有匹配的项目') }}</p>
        </div>
      </div>
      <div class="project-content">
      <p v-if="workspace && !selected && !busy" class="project-instruction">{{ tr('选择项目后自动匹配本机仓库。只查看项目或审核工单，无需开启手机开发。') }}</p>
      <div v-if="selected && ids.includes(selected) && data?.receiver !== false && (data?.summary || data?.state === 'unsupported')" class="project-views">
        <button :aria-pressed="!diagnostics" @click="diagnostics = false">{{tr('项目设置')}}</button>
        <button :aria-pressed="diagnostics" @click="diagnostics = true">{{tr('诊断')}}</button>
      </div>
    <select
      v-if="!workspace && visibleIds.length"
      v-model="selected"
      :aria-label="tr('浏览项目')"
      @change="read('summary')"
    >
      <option value="">{{ tr('选择项目，查看仓库和开发设置') }}</option>
      <option v-for="p in visibleIds" :key="p" :value="p">
        {{ data?.summary?.project_id === p ? data.summary.name : names?.[p] || p }}
      </option>
    </select>
    <p v-if="busy" role="status">{{ tr('正在核对项目…') }}</p>
    <p v-else-if="data && errors[data.state]" role="status">
      {{ displayMessage(errors[data.state]) }}
    </p>
    <p v-else-if="data?.state === 'listed' && !ids.length">{{ tr('没有可见项目。') }}</p>
    <div v-if="data?.state==='summary_denied' && selected" class="wu-actions">
      <button class="primary" :disabled="busy" @click="openBoard">{{tr('打开项目看板')}}</button>
      <button class="outline" :disabled="busy" @click="read('summary')">{{tr('重新读取')}}</button>
      <p v-if="boardFailed" role="alert">{{tr('无法打开看板，请使用下方地址。')}}</p>
    </div>
    <template v-if="!diagnostics && data?.summary">
      <div class="wu-actions"><h3>{{ data.summary.name }}</h3>
        <button v-if="workspace" class="wu-link" :disabled="busy" @click="openBoard">{{tr('打开项目看板')}}</button>
      </div>
      <slot v-if="workspace && !busy && data.state === 'ready' && data.summary.project_id === selected && ids.includes(selected)"
        name="brief" :project="selected" />
      <p v-if="boardFailed" role="alert">{{tr('无法打开看板，请使用下方地址。')}}</p>
      <p v-if="!data.summary.repository">{{ tr('此项目没有绑定仓库，无需选择目录。') }}</p>
      <template v-else>
        <p>
          {{ data.summary.repository.full_name }} ·
          {{ data.summary.repository.target }}
        </p>
        <div class="repo-path" v-if="data.directory">
          <span>{{ data.directory }}</span>
          <button class="wu-link" :disabled="busy" @click="read('pick')">{{tr('更换目录')}}</button>
        </div>
        <template v-else>
          <p v-if="data.match === 'unverified'" role="status">{{ tr(' 未能核实 GitHub 仓库编号，请检查所选目录和 GitHub CLI 登录。原记录未变。 ') }}</p>
          <div class="wu-actions">
            <button class="outline" @click="read('locate')">{{ tr(' 从已授权目录匹配 ') }}</button>
            <button class="outline" @click="read('pick')">{{ tr('选择本机仓库') }}</button>
          </div>
        </template>
        <slot v-if="data.directory" name="development" :project="selected" />
        <p v-if="data.partial && !data.directory">{{ tr('本机盘点不完整，也可以手动选择。') }}</p>
        <p v-if="data.candidates?.length === 0">{{ tr('已盘点的目录中没有匹配项。') }}</p>
        <p v-if="!data.directory && (data.candidates?.length ?? 0) > 1">{{ tr('找到多个仓库，请选择本机目录。') }}</p>
        <button
          v-for="c in data.directory ? [] : data.candidates"
          :key="c.id"
          class="wu-link"
          @click="read('choose', c.id)"
        >{{ c.path }}
        </button>
      </template>
    </template>
    <div
      v-if="
        diagnostics && selected &&
        ids.includes(selected) &&
        data?.receiver !== false && (data?.summary || data?.state === 'unsupported')
      "
      class="checks"
    >
      <p>{{tr('仅用于排查连接或工单问题，不会启动任务或更改授权。')}}</p>
      <div class="wu-actions">
        <select
          :aria-label="tr('要检查的操作')"
          v-model="operation"
          @change="resetCheck()"
        >
          <option value="manual">{{ tr('手动打开工单') }}</option>
          <option value="development">{{ tr('受管开发') }}</option>
          <option value="hook">{{ tr('Hook 接入') }}</option>
        </select>
        <select :aria-label="tr('检查工具')" v-model="tool" @change="resetCheck()">
          <option
            v-for="(label, id) in {
              codex: 'Codex',
              dsh: 'DSH',
              agy: 'Antigravity',
              grok: 'Grok',
              codebuddy: 'CodeBuddy',
              cursor: 'Cursor',
              other: tr('其他工具'),
            }"
            :key="id"
            :value="id"
          >
            {{ displayMessage(label) }}
          </option>
        </select>
        <button class="outline" :disabled="busy" @click="read('check')">
          {{ data.readiness ? tr('重新检查') : tr('检查本机') }}
        </button>
      </div>
      <details>
        <summary>{{tr('补充已核实的配置状态')}}</summary>
        <p>{{tr('只记录本项目当前工具的手动观察，不读取配置。未选择即未知。')}}</p>
        <label v-for="k in ['skill','mcp','plugin','hook']" :key="k">
          {{ tr(dimensions[k]) }}
          <select :value="inventory[k] ?? null" @change="inventory[k]=($event.target as HTMLSelectElement).selectedIndex===0?null:($event.target as HTMLSelectElement).selectedIndex===1;resetCheck(true)">
            <option :value="null">{{tr('未知')}}</option><option :value="true">{{tr('启用')}}</option><option :value="false">{{tr('缺少或禁用')}}</option>
          </select>
        </label>
      </details>
      <template v-if="operation !== 'hook'">
        <label
          >{{ tr('要排查的工单号 ') }}<input
            v-model="ticket"
            :aria-label="tr('原工单号')"
            maxlength="64"
            autocomplete="off"
            :placeholder="tr('如 WI-031')"
            @input="resetCheck(true)"
          />
        </label>
        <p>
          {{ data.summary?.name || selected }} · {{ tool }} ·
          {{ operation === "manual" ? tr('只读核对') : tr('准备改文件') }}
        </p>
        <p v-if="operation === 'manual'">{{ tr(' 只向已连接的 Hub 核对项目。工单号用于定位，不认领、不创建工作树、不调用模型，也不计费。 ') }}</p>
        <p v-else>{{ tr(' 预检只查询 Hub 与本机回执。到 Hub 原票选同一工具并确认后，工具会在工作树改文件，工单和相关代码可能发送给工具服务商，消耗额度或产生费用。 ') }}</p>
        <div class="wu-actions">
          <button
            class="outline"
            :disabled="busy || !/^[A-Z0-9]+-[0-9]+$/i.test(ticket.trim())"
            @click="read('task')"
          >
            {{ operation === "manual" ? tr('只读核对项目') : tr('核对原票与执行') }}
          </button>
          <button
            v-if="operation === 'development'"
            class="wu-link"
            @click="emit('tasks')"
          >{{ tr(' 查看任务记录 ') }}</button>
        </div>
        <template v-if="data.task">
          <strong
            >{{ data.task.key }} ·
            {{ data.task.delivered ? tr('已交付') : data.task.merged ? tr('已合入 main') : data.task.receipt?.changed ? tr('已记录代码变更') : data.task.state === "checked" ? tr('项目核对完成，工单内容未读取') : data.task.state === "confirm" ? tr('可前往 Hub 确认') : data.task.state === "existing" ? tr('请核对原执行或依赖') : tr('仅提供原票地址') }}</strong
          >
          <p v-if="data.task.receipt">
            {{ tr('{0} · {1}。请在任务记录核对，勿重复派发。 ', displayMessage(phases[data.task.receipt.phase]) || tr('状态待核实'), data.task.receipt.execution || tr('未确认执行编号')) }}</p>
          <p v-if="data.task.state === 'unverified'">{{ tr(' 未能核实票号、工具或授权。请到 Hub 核对后重试。 ') }}</p>
          <p v-if="data.task.state === 'existing'">{{ tr(' 工单状态 {0}。请到原票查看进度，页面不会自动重发。 ', displayMessage(data.task.ticketState)) }}</p>
          <button
            v-if="['checked', 'confirm'].includes(data.task.state)"
            class="outline"
            @click="read('open')"
          >
            {{ data.task.state === "confirm" ? tr('去 Hub 确认派发') : tr('在 Hub 查看原票') }}
          </button>
        </template>
      </template>
      <template v-if="data.readiness">
        <p role="status">
          {{ displayMessage(states[data.readiness.state]) }} · {{ displayMessage(data.readiness.next) }}
        </p>
        <details>
          <summary>{{ tr('查看各项依据') }}</summary>
          <p v-for="c in data.readiness.checks" :key="c.code">
            <b>{{ displayMessage(labels[c.code]) }} · {{ displayMessage(states[c.state]) }}</b> ·
            {{ displayMessage(c.reason) }} · {{ displayMessage(c.next_action) }}
            <small
              >{{ c.source }} ·
              {{ new Date(c.observed_at * 1000).toLocaleString(language()) }}</small
            >
          </p>
          <p v-for="r in data.readiness.instances" :key="r.instance">{{ tr(' 实例 {0} · {1}', r.instance, displayMessage(states[r.state])) }}
          </p>
        </details>
        <details v-if="data.readiness.differences?.length">
          <summary>{{tr('本次打开以来的环境变化')}} · {{data.readiness.differences.filter(d=>d.changed).length}}</summary>
          <p>{{tr('对照上次成功观察。PATH 只比较本机候选目标，配置由你核实。变化不证明故障原因。')}}</p>
          <p v-for="d in data.readiness.differences" :key="d.kind+d.instance">
            <b>{{tool}} · {{tr(dimensions[d.kind])}} {{d.instance}}</b>
            {{d.baseline ? stamp(d.baseline)+' '+tr(d.previous || '未知') : tr('尚无对照')}} → {{tr(d.current || '未验证')}} · {{stamp(d.at)}}
            <strong v-if="d.changed"> · {{ tr('已变化') }}</strong>
            <small>{{displayMessage(labels[d.check])}} · {{ d.check==='HOOK_WORKING' ? tr('Hook 接入') : tr('受管开发')}}</small>
            <button type="button" class="outline" :disabled="busy" @click="read('check')">{{tr('复检此工具')}}</button>
          </p>
        </details>
        <div v-if="data.readiness.cursorPlan">
          <p>{{ tr(' 预览 · 将 Cursor 会话启动的旧脚本替换为本机 CLI，保留其余 Hook。核对后在终端应用，再点击「重新检查」。 ') }}</p>
          <input
            readonly
            :aria-label="tr('Cursor 修复命令')"
            :value="
              'wumode hook repair-cursor --apply ' + data.readiness.cursorPlan
            "
            @focus="($event.target as HTMLInputElement).select()"
          />
        </div>
      </template>
    </div>
    <label v-if="!workspace && selected && ids.includes(selected)"
      >{{ data?.task ? tr('原票地址（可复制）') : tr('Hub 看板地址') }}
      <input
        readonly
        :value="data?.task?.url || origin + '/app/#board?project=' + selected"
        @focus="($event.target as HTMLInputElement).select()"
      />
    </label>
      </div>
    </div>
  </section>
</template>
<style scoped>
.project-toolbar strong { font-size: 17px; }
 .project-toolbar,.repo-path,.project-views,.project-content .wu-actions { display:flex; align-items:center; gap:10px; flex-wrap:wrap; margin:0; }
.project-toolbar,.repo-path { justify-content:space-between; }
.project-split { display:grid; grid-template-columns:minmax(155px,28%) minmax(0,1fr); gap:22px; }
.project-content,.project-list,.project-rail { display:grid; min-width:0; gap:10px; align-content:start; }
.project-list { max-height:270px; overflow:auto; gap:3px; }
.project-rail { border-right:1px solid var(--wu-divider); padding-right:14px; }
.project-list button,.project-views button { margin:0; border:0; background:transparent; color:var(--wu-muted); padding:9px 12px; border-radius:8px; overflow-wrap:anywhere; }
.project-list button:hover,.project-views button:hover { background:#7952d20b; }
.project-list button[aria-pressed=true],.project-views button[aria-pressed=true] { color:var(--wu-accent); background:#7952d216; font-weight:600; }
.project-views { gap:4px; padding-bottom:10px; border-bottom:1px solid var(--wu-divider); }
.project-instruction { align-self:center; color:var(--wu-muted); padding:18px 0; line-height:1.6; }
.repo-path { color:var(--wu-muted); }
@media(max-width:760px){.project-split{grid-template-columns:1fr;gap:14px}.project-rail{border:0;padding:0}.project-list{max-height:150px}}
.project-browser {
  display: grid;
  gap: 10px;
  overflow-wrap: anywhere;
  min-width: 0;
}
.project-browser p,
.project-browser h3 {
  margin: 0;
}
.project-browser select,
.project-browser input {
  width: 100%;
  min-width: 0;
}
.checks {
  display: grid;
  gap: 8px;
  min-width: 0;
}
.checks select {
  width: auto;
  flex: 1;
  min-width: 106px;
}
.checks small {
  display: block;
  color: inherit;
  opacity: 0.8;
}
.checks details p {
  margin-block: 10px;
}
.project-browser button {
  white-space: normal;
  text-align: left;
}
</style>
