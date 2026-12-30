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
import Actions from "./DiscoveryTaskActions.vue";
import type { provideHub } from "./hubPresence";
defineProps<{
  online: boolean;
  stale?: boolean;
  pairing?: ReturnType<typeof provideHub>["pairing"]["value"];
}>();
const emit = defineEmits<{ go: [id: string] }>();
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
    <DiscoveryQueue :online="online" :stale="stale" @pending="queue = $event" />
    <p v-if="s.readError" role="alert">
      {{ s.readError }}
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
    <template v-if="s.ready && !task && !first && !queue">
      <section class="paper starter">
        <div class="opening">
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
