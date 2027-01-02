<script setup lang="ts">
import {
  Activity,
  FolderSearch,
  GitFork,
  FolderPlus,
  Boxes,
  ArrowRight,
  ChevronRight,
  CheckCheck,
  CloudOff,
  X,
  Plus,
  GitBranch,
  Terminal,
  SlidersHorizontal,
  FolderGit2,
  MessagesSquare,
  Check,
  ChartPie,
  HardDrive,
  FileText,
} from "@lucide/vue";
import {
  computed,
  inject,
  ref,
  type Ref,
  onMounted,
  nextTick,
  watch,
} from "vue";
import { DeckButton as Btn } from "./design";
import { useDiscovery, t, time, useRelativeTime } from "./discoveryState";
import DiscoveryObservers from "./DiscoveryObservers.vue";
import FolderArt from "./DiscoveryFolderArt.vue";
import DiscoveryQueue from "./DiscoveryQueue.vue";
import FollowUps from "./FollowUps.vue";
import type { FollowUp } from "./followUps";
import Actions from "./DiscoveryTaskActions.vue";
import type { provideHub } from "./hubPresence";
import type LocalMonitor from "./LocalMonitor.vue";
import { displayMessage } from "./messages";
import { useInventory } from "./inventory";
const props = defineProps<{
  active?: boolean;
  size?: (n:number|null)=>string;
  online: boolean;
  stale?: boolean;
  pairing?: ReturnType<typeof provideHub>["pairing"]["value"];
  resources?: InstanceType<typeof LocalMonitor>["overview"];
}>();
const inventory = useInventory();
const emit = defineEmits<{ localProjects: []; go: [id: string]; follow:[item:FollowUp]; folders: [target?: "drives" | "import"] }>();
const configured = inject<Ref<boolean>>("hubConfigured", ref(false));
const {
  state: s,
  projects,
  projectName,
  project,
  showTask,
  newTask,
  tool,
  status,
  phase,
  labels,
  load,
} = useDiscovery();
const queue = ref(false),
  root = ref<HTMLElement>();
const starts = computed(() => [
  {
    id: "monitor",
    icon: Activity,
    label: t("查看电脑资源", "View system resources"),
    hint: t(
      "无需登录 · 手动开始，只读查看显存、内存和 CPU",
      "No login · Start read-only GPU memory, RAM and CPU sampling manually",
    ),
  },
  {
    id: "scan",
    icon: FolderSearch,
    label: t("扫描文件夹", "Scan a folder"),
    hint: t(
      "无需登录 · 只读统计文件大小，不移动文件",
      "No login · Read-only size statistics. No files moved.",
    ),
  },
  {
    id: "newTask",
    icon: GitFork,
    label: t("从 Git 仓库建任务", "Create a task from Git"),
    hint: t(
      "手动编辑无需登录 · 确认后在独立目录写入副本",
      "No login for manual edits · Confirm before writing a separate copy",
    ),
  },
]);
const first = computed(() => projects.value[0]),
  task = computed(() => s.tasks[0]);
const progress = computed(() =>
  !task.value
    ? undefined
    : phase(task.value) === "completed"
      ? 100
      : phase(task.value) === "pending"
        ? 0
        : undefined,
);
const intro = computed(() => !task.value && first.value);
const skipKey = "wumode.deck.home.folders.skipped";
const skipped = ref(false);
try {
  skipped.value = localStorage.getItem(skipKey) === "1";
} catch { /* Preferences may be unavailable in a restricted webview. */ }
const guide = computed(() => s.ready && !s.readError && !first.value && !task.value &&
  !queue.value && !s.choices.length && !skipped.value && !inventory.last);
async function skip() {
  skipped.value = true;
  try { localStorage.setItem(skipKey, "1"); } catch { /* Keep this window's choice. */ }
  await nextTick();
  root.value?.querySelector<HTMLButtonElement>("[data-home-folders]")?.focus();
}
watch(()=>props.active, active=>{ if(active) void load(); });
const scan = computed(()=>inventory.latest);
const patrol = computed(()=>{
  const state = inventory.state;
  if(inventory.stale || state.sequence < 0) return "—";
  if(state.paused) return t("已暂停","Paused");
  if(state.patrol_observing) return t("只读","Read-only");
  return state.patrol_enabled ? t("已开启","On") : t("未开启","Off");
});
const growth = computed(() => inventory.stale ? [] : inventory.state.patrol_growth ?? []);
const percent = (n: number | null) => n == null ? "—" : Math.round(n) + "%";
const gib = (n: number | null) =>
  n == null || !Number.isFinite(n) || n < 0 ? "—" : (n / 1073741824).toFixed(1) + " GiB";
const draft = computed(() => !!s.draft.title.trim() || !!s.draft.repo);
const ago = useRelativeTime();
const rowColors = ["violet", "ocean", "pine", "clay"];
const colors = ["pine", "violet", "ocean"];
onMounted(() => {
  void load();
});
watch(
  () => s.receipt,
  async (value) => {
    if (!value || s.remoteReceipt) return;
    await nextTick();
    root.value?.closest("main")?.scrollTo?.(0, 0);
    root.value
      ?.querySelector<HTMLElement>(".priority:not(:disabled), .rows .row")
      ?.focus();
  },
);
</script>
<template>
  <div ref="root" :class="{ dense: s.layout.compact }" data-discovery-home>
    <div v-if="s.receipt" class="receipt" role="status">
      <CheckCheck /><span>{{ s.receipt }}</span
      ><button
        class="icon"
        :aria-label="t('收起反馈', 'Dismiss')"
        @click="s.receipt = ''"
      >
        <X />
      </button>
    </div>
    <div v-if="pairing?.status === 'restricted' || pairing?.status === 'unknown'" class="connection">
      <CloudOff />
      <span>
        {{ pairing.status === 'restricted'
          ? t("Hub 访问受限", "Hub access restricted")
          : t("Hub 配对状态暂时无法核实", "Hub pairing unavailable") }}
        <template v-if="pairing.checkedAt">
          · {{ t("上次核对", "Last checked") }} {{ time(pairing.checkedAt) }}
        </template>
      </span>
      <button class="text" @click="emit('go', 'device')">
        {{ t("设备连接", "Device connections") }}
      </button>
    </div>
    <div v-else-if="configured && !online && pairing?.status !== 'loading'" class="connection">
      <CloudOff />{{
        t(
          "Hub 已离线，远端请求暂停核对。本机任务仍可继续。",
          "Hub is offline. Remote requests are paused. Local work can continue.",
        )
      }}<button class="text" @click="emit('go', 'device')">
        {{ t("重新连接", "Reconnect") }}
      </button>
    </div>
    <div v-else-if="online && !stale && !inventory.stale && inventory.state.sequence >= 0 && inventory.state.paused" class="connection">
      <CloudOff />
      {{ t("Deck 已暂停接收新任务", "Deck is not taking new tasks") }}
      <button class="text" @click="emit('go', 'device')">{{ t("查看设置", "View settings") }}</button>
    </div>
    <section v-if="!guide" class="local-progress" data-local-progress :aria-label="t('本机管理','This PC')">
      <div class="home-links">
        <button class="text" data-home-drives @click="emit('folders','drives')">
          <HardDrive />{{ t("磁盘扫描","Disk scan") }}
        </button>
        <button class="text" data-home-folders @click="emit('folders')">
          <FolderSearch />{{ scan && !s.choices.length && !s.readError ? t("继续选择常用目录","Continue choosing folders") : t("常用目录","Folders") }}
          <span v-if="s.ready && !s.readError && s.choices.length">{{ s.choices.length }}</span>
        </button>
        <button class="text" data-home-projects @click="emit('localProjects')">
          <FolderGit2 />{{t("项目列表","Project list")}}
        </button>
        <button class="text" data-home-patrol @click="emit('go','report')">
          <Activity />{{ t("巡检","Patrol") }} · {{patrol}}
          <span v-if="growth.length">{{ t("增长提醒", "Growth alerts") }} · {{ growth.length }}</span>
        </button>
      </div>
      <button v-if="scan" data-home-result class="text" @click="emit('go','files')">
        {{t("最近扫描","Latest scan")}} #{{scan.id}} · {{size?.(scan.bytes) ?? gib(scan.bytes)}}
        <template v-if="scan.status==='partial'"> · {{ t("部分完成","Partial") }}</template>
        <template v-else-if="scan.change"> · {{t("变化","Change")}} {{scan.change.delta>0?"+":scan.change.delta<0?"−":""}}{{size?.(Math.abs(scan.change.delta)) ?? gib(Math.abs(scan.change.delta))}}</template>
        <ChevronRight />
      </button>
      <button class="text" data-home-notice v-if="!inventory.stale && (inventory.state.capacity_notice || inventory.state.patrol_message)"
        @click="emit('go','report')">{{ displayMessage(inventory.state.capacity_notice || inventory.state.patrol_message || "") }}</button>
    </section>
    <DiscoveryQueue :online="online" :stale="stale" @pending="queue = $event" />
    <p v-if="s.readError" role="alert">
      {{ s.readError }}
      <span v-if="!s.checkedAt">{{ t("任务数量未知，仍可选择本机仓库。", "Task count unknown. You can still select a local repository.") }}</span>
      <span v-if="s.checkedAt">
        {{ t("显示上次读取的本机记录", "Showing local records from") }} · {{ time(s.checkedAt) }}
      </span>
      <button class="text" :disabled="s.loading" @click="load">
        {{ t("重试", "Retry") }}
      </button>
    </p>
    <p v-if="s.error && !s.panel" role="alert">{{ s.error }}</p>
    <p v-if="!s.ready && s.loading" role="status">
      {{ t("正在读取本机项目…", "Loading local projects…") }}
    </p>
    <section v-if="guide" class="paper folder-guide">
      <header>
        <details>
          <summary>{{ t("保存后会怎样？", "What happens when I save?") }}</summary>
          <p>{{ t("保存的目录会留在本机，方便下次对比。已开启自动巡检时，新保存的目录也会加入巡检。自动清理仍按原有规则执行。",
            "Saved folders stay on this device for comparison. If automatic checks are on, they include new folders. Existing cleanup rules still apply.") }}</p>
        </details>
        <button class="text" data-skip-folders @click="skip">{{ t("稍后设置", "Maybe later") }}</button>
      </header>
      <div class="opening first-folders">
       <div>
        <h2>{{ t("从常用目录开始", "Start with your folders") }}</h2>
        <p>{{ t("先看看模型、作品和缓存各占多少空间。下次盘点，就能对比哪些目录变大了。",
          "See how much space models, artwork and caches use. Compare changes after your next scan.") }}</p>
        <div class="flow">
          <Btn kind="primary" data-find-folders @click="emit('folders', 'drives')">
            <FolderSearch />{{ t("磁盘扫描", "Disk scan") }}
          </Btn>
        </div>
       </div>
       <FolderArt />
      </div>
      <div class="folder-options">
        <button data-choose-folder @click="emit('go', 'scan')">
          <FolderPlus />{{ t("自己选择文件夹", "Choose a folder") }}<ChevronRight />
        </button>
        <button data-import-folders @click="emit('folders', 'import')">
          <FileText />{{ t("导入已有目录清单", "Import a folder list") }}<ChevronRight />
        </button>
      </div>
    </section>
    <div v-if="s.ready && !queue" class="home-links">
      <button class="text" data-home-activity @click="emit('go', 'sessions')">
        <MessagesSquare />{{ t("AI 活动", "AI activity") }}
      </button>
      <button class="text" @click="emit('go', 'usage')">
        <ChartPie />{{ t("查看用量", "View usage") }}
      </button>
      <button v-if="guide || first || task" class="text" @click="emit('go', 'monitor')">
        <Activity />{{ t("系统资源", "Resources") }}
      </button>
    </div>
    <FollowUps :online="online" :stale="stale" @open="emit('follow',$event)" />
    <button v-if="resources && !queue" class="paper metrics" @click="emit('go', 'monitor')">
      <span class="sample">{{ t("全机采样", "System sample") }} · {{ time(resources.at) }}<ChevronRight /></span>
      <span>{{ t("内存", "RAM") }}<strong>{{ percent(resources.memory) }}</strong></span>
      <span>CPU<strong>{{ percent(resources.cpu) }}</strong></span>
      <span>{{ t("显存", "VRAM") }}<strong>{{ gib(resources.vram) }}</strong></span>
      <span>{{ t("系统盘可用", "System disk free") }}<strong>{{ gib(resources.free) }}</strong></span>
    </button>
    <template v-if="s.ready && !task && !first && !queue">
      <section class="paper starter">
        <div v-if="!guide && !skipped && !resources" class="opening">
          <div>
            <h2>{{ t("先从这台电脑开始", "Start on this computer") }}</h2>
            <p>
              {{
                t(
                  "无需连接 Hub，选择你现在想做的事。",
                  "Choose what you want to do. No Hub connection needed.",
                )
              }}
            </p>
          </div>
          <FolderArt />
        </div>
        <div class="rows starts">
          <button
            v-for="(item, i) in starts"
            :key="item.id"
            class="row start-row"
            :aria-label="item.label"
            :aria-describedby="'start-info-' + i"
            :data-start="item.id"
            @click="emit('go', item.id)"
          >
            <span class="symbol" :class="colors[i]"
              ><component :is="item.icon"
            /></span>
            <span class="name"
              ><strong>{{ item.label }}</strong
              ><small :id="'start-info-' + i">{{ item.hint }}</small></span
            ><ChevronRight />
          </button>
        </div>
      </section>
      <div class="more between">
        <div class="inline">
          <button class="text" @click="emit('go', 'register')">
            <FolderPlus />{{ t("登记本机项目", "Register local project") }}
          </button>
          <button class="text" @click="emit('go', 'tools')">
            <Boxes />{{ t("管理 AI 工具", "Manage AI tools") }}
          </button>
        </div>
        <button class="text" @click="emit('go', 'all')">
          {{ t("全部功能", "All features") }}<ArrowRight />
        </button>
      </div>
    </template>
    <template v-else-if="s.ready">
      <section v-if="first && intro && !queue" class="paper welcome registered">
        <div>
          <h2>{{ first.name }}</h2>
          <p>{{ first.path || t("目录已失效", "Directory unavailable") }}</p>
          <div class="flow">
            <Btn class="priority" kind="primary" @click="newTask(first.root)"
              ><Plus />{{ t("新建第一个任务", "Create your first task") }}</Btn
            >
            <Btn kind="quiet" @click="project(first.id)"
              >{{ t("项目详情", "Project details") }}<ChevronRight
            /></Btn>
          </div>
        </div>
        <FolderArt />
      </section>
      <section v-else-if="task && !queue" class="paper ongoing">
        <div class="mission">
          <div class="task-title">
            <h2 :title="task.title">{{ task.title }}</h2>
            <span
              class="badge"
              :class="{
                paused: ['pending', 'paused', 'interrupted'].includes(
                  phase(task),
                ),
              }"
              >{{ status(task) }}</span
            >
          </div>
          <div class="flow context">
            <span>{{ projectName(task) }}</span><span :title="task.branch"
              ><GitBranch />{{ task.branch }}</span
            >
          </div>
          <p class="task-meta" :title="time(task.updated)">
            {{ tool(task) }} · {{ ago(task.updated) }}
          </p>
          <Actions :task="task" />
        </div>
        <div class="milestones">
          <div class="between">
            <strong>{{ t("执行进度", "Progress") }}</strong><b>{{
              progress === undefined ? t("未知", "Unknown") : progress + "%"
            }}</b>
          </div>
          <div
            class="track"
            role="progressbar"
            :aria-label="t('任务进度', 'Task progress')"
            aria-valuemin="0"
            aria-valuemax="100"
            :aria-valuenow="progress"
            :aria-valuetext="
              progress === undefined
                ? t('进度未知', 'Progress unknown')
                : undefined
            "
          >
            <i :style="{ width: (progress ?? 0) + '%' }" />
          </div>
          <ol>
            <li class="past">
              <span><Check /></span
              >{{ t("已创建独立工作副本", "Working copy created") }}
            </li>
            <li :class="{ past: progress === 100, now: progress !== 100 }">
              <span><Check v-if="progress === 100" /></span
              >{{ progress === 100 ? tool(task) : status(task) }}
            </li>
            <li :class="{ past: progress === 100 }">
              <span><Check v-if="progress === 100" /></span
              >{{ t("完成任务", "Complete task") }}
            </li>
          </ol>
        </div>
      </section>
      <section v-else-if="task" class="paper resume-line">
        <button class="row" :title="task.title" @click="showTask(task)">
          <span class="symbol violet"><Terminal /></span
          ><span class="name"
            ><strong>{{ task.title }}</strong
            ><small
              >{{ t("本机", "Local") }} · {{ projectName(task) }}</small
            ></span
          ><span>{{ status(task) }}</span
          ><ChevronRight />
        </button>
      </section>
      <div class="between subhead">
        <div
          class="tabs"
          role="group"
          :aria-label="t('最近工作', 'Recent work')"
        >
          <button
            v-for="(label, i) in labels"
            :key="label"
            :aria-pressed="s.tab === i"
            @click="s.tab = i"
          >
            {{ label }}
          </button>
        </div>
        <div class="inline">
          <button
            class="text"
            @click="emit('go', 'layout')"
            :title="t('自定义布局', 'Customize layout')"
            :aria-label="t('自定义布局', 'Customize layout')"
          >
            <SlidersHorizontal />
          </button>
          <button
            class="text"
            v-if="s.tab === 0"
            @click="emit('go', 'register')"
          >
            <FolderPlus />{{ t("登记项目", "Register project") }}
          </button>
          <button
            class="text"
            v-if="draft || queue || (!intro && task?.phase !== 'completed')"
            @click="emit('go', 'newTask')"
          >
            <Plus />{{
              draft
                ? t("继续编辑", "Continue draft")
                : t("新建任务", "New task")
            }}
          </button>
        </div>
      </div>
      <div class="paper rows" v-if="s.tab === 0">
        <p class="empty-note" v-if="!projects.length">
          {{ t("还没有登记本机项目。", "No local projects registered.") }}
        </p>
        <button
          class="row"
          :data-project-id="p.id.join()"
          :title="p.name + ' · ' + p.path"
          v-for="(p, i) in projects"
          :key="p.id.join()"
          @click="project(p.id)"
        >
          <span class="symbol" :class="rowColors[i % 4]"><FolderGit2 /></span
          ><span class="name"
            ><strong>{{ p.name }}</strong
            ><small>{{
              p.path || t("目录已失效", "Directory unavailable")
            }}</small></span
          >
          <span v-if="p.branch" class="row-branch" :title="p.branch"
            ><GitBranch />{{ p.branch }}</span
          ><span class="time" :title="time(p.updated)">{{
            ago(p.updated)
          }}</span
          ><ChevronRight />
        </button>
      </div>
      <div v-else class="paper rows">
        <button
          v-for="(item, i) in s.tasks"
          :key="item.branch"
          :data-task-id="item.branch"
          :title="item.title"
          class="row"
          @click="showTask(item)"
        >
          <span class="symbol" :class="rowColors[i % 4]"
            ><MessagesSquare /></span
          ><span class="name"
            ><strong>{{ item.title }}</strong
            ><small>{{ projectName(item) }} · {{ tool(item) }}</small></span
          >
          <span>{{ status(item) }}</span><span
            class="time"
            :title="time(item.updated)"
            >{{ ago(item.updated) }}</span
          ><ChevronRight />
        </button>
        <DiscoveryObservers :empty="!s.tasks.length" />
      </div>
    </template>
  </div>
</template>
<style scoped>
.paper.folder-guide {
  background: linear-gradient(110deg, #f8f6ff, #eee9ff);
}
.folder-guide header, .folder-options button {
  display: flex;
  justify-content: space-between;
  padding: 0 var(--pad);
  gap: 12px;
}
.folder-guide header { align-items: baseline; padding-top: 6px; }
.folder-guide summary { cursor: pointer; color: var(--wu-muted); }
.folder-guide header button { flex-shrink: 0; padding-right: 0; }
.folder-guide header p { margin: 8px 0; line-height: 1.6; }
.folder-options button {
  width: 100%;
  min-height: 44px;
  align-items: center;
  background: white;
  color: inherit;
}
.folder-options button + button { border-top: 1px solid var(--wu-divider); }
.folder-options button:hover { background: #faf9ff; }
.folder-options svg { width: 18px; color: var(--wu-muted); }
.folder-options svg:last-child { margin-left: auto; }
.opening.first-folders { background: transparent; padding-block: 6px 16px; }
.first-folders .flow { margin-top: 12px; }
.first-folders p { max-width: 32em; line-height: 1.6; }
.local-progress { margin-bottom:12px; border-bottom:1px solid var(--wu-divider); padding-bottom:8px; }
.local-progress .home-links { margin:0; }
.local-progress > button { padding-left:0; color:var(--wu-muted); font-size:13px; white-space:normal; overflow-wrap:anywhere; text-align:left; }
.home-links { display: flex; flex-wrap: wrap; gap: 2px 8px; margin: 4px 0 10px; }
.home-links button:first-child { padding-left: 0; }
.metrics {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(108px, 1fr));
  width: 100%;
  margin-bottom: 14px;
  gap: 8px;
  padding: 14px var(--pad);
  text-align: left;
  color: var(--wu-muted);
  font-size: 13px;
}
.metrics .sample { grid-column: 1 / -1; display: flex; justify-content: space-between; }
.metrics strong { display: block; color: var(--wu-ink); font-size: 18px; font-variant-numeric: tabular-nums; }
.metrics:hover { border-color: var(--wu-accent); }
.row .name strong,
.task-title h2,
.registered h2,
.registered p,
.context span {
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
  max-width: 100%;
  min-width: 0;
}
.task-title h2 {
  flex: 1;
}
.context span {
  display: block;
}
.context span svg {
  display: inline;
  vertical-align: middle;
}

.registered > div,
.mission,
.name,
.context span,
.row-branch,
.receipt span {
  min-width: 0;
  overflow-wrap: anywhere;
}
.row-branch {
  max-width: 31%;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.task-title h2,
.context span {
  overflow-wrap: anywhere;
}
.context svg,
.row-branch svg {
  flex-shrink: 0;
}
</style>
