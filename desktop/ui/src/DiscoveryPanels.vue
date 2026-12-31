<script setup lang="ts">
import { computed, nextTick, ref, watch } from "vue";
import {
  Folder,
  FolderPlus,
  SquareTerminal,
  ChevronRight,
  Plus,
  GitBranch,
} from "@lucide/vue";
import { DeckButton as Btn, DeckDialog, DeckChoice } from "./design";
import { useDiscovery, key, same, t, time, type Panel } from "./discoveryState";
import Register from "./DiscoveryRegister.vue";
import Create from "./DiscoveryCreate.vue";
import Actions from "./DiscoveryTaskActions.vue";
const props = defineProps<{ online: boolean }>();
const emit = defineEmits<{ go: [id: string, root?: number[]]; complete: [] }>();
const {
  state: s,
  projects,
  projectName,
  project,
  showTask,
  newTask,
  tool,
  status,
  labels,
  prefer,
  load,
} = useDiscovery();
const item = computed(() =>
  projects.value.find((p) => key(p.id) === s.projectId),
);
const task = computed(() => s.tasks.find((p) => p.branch === s.taskId));
const related = computed(() =>
  s.tasks.filter((p) => same(p.repo, item.value?.path ?? "")),
);
const title = computed(() =>
  s.panel
    ? {
        register: t("登记本机项目", "Register local project"),
        newTask: t("新建任务", "New task"),
        projects: t("本机项目", "Local projects"),
        project: t("项目详情", "Project details"),
        task: t("任务详情", "Task details"),
        layout: t("自定义布局", "Customize layout"),
        requestHistory: t("处理记录", "Decision history"),
      }[s.panel]
    : "",
);
const stack = ref<HTMLElement>();
type Origin = { panel: "projects" | "project"; id: string; top: number };
const origins = ref<Origin[]>([]);
function remember(panel: Origin["panel"], id: string) {
  const top = stack.value?.closest(".dk-dialog-body")?.scrollTop ?? 0;
  origins.value.push({ panel, id, top });
}
async function back() {
  const previous = origins.value.pop();
  s.panel = previous?.panel;
  if (!previous) return;
  await nextTick();
  if (s.panel !== previous.panel) return;
  const body = stack.value?.closest(".dk-dialog-body");
  if (body) body.scrollTop = previous.top;
  const rows = stack.value?.querySelectorAll<HTMLButtonElement>("[data-origin]") ?? [];
  Array.from(rows).find(row => row.dataset.origin === previous.id)?.focus({ preventScroll: true });
}
const missingSource = ref(false);
let projectRead = 0;
let sourceRoot: number[] | undefined;
async function readProjects(root?: number[]) {
  const request = ++projectRead;
  missingSource.value = false;
  await load();
  if (request !== projectRead || s.panel !== "projects" || !root || s.readError) return;
  const source = projects.value.find(p => key(p.root) === key(root));
  if (source && !s.loading) project(source.id);
  else missingSource.value = true;
}
function open(panel: Panel, root?: number[]) {
  if (s.panel === "register" || s.panel === "newTask") return;
  if (panel === "requestHistory" && !props.online) return;
  if (panel === "newTask") {
    newTask(root);
    return;
  }
  s.panel = panel;
  if (panel === "projects") {
    sourceRoot = root;
    origins.value = [];
    void readProjects(root);
  }
}
watch(
  () => s.panel,
  (panel) => {
    if (panel !== "projects") projectRead++;
    if (!panel || !["task", "project", "projects"].includes(panel)) origins.value = [];
    if (
      panel === "register" ||
      (panel === "newTask" && !s.ready)
    )
      void load();
  },
);
defineExpose({ open });
</script>
<template>
  <Register v-if="s.panel === 'register'" @complete="emit('complete')" />
  <Create
    v-else-if="s.panel === 'newTask'"
    @complete="emit('complete')"
    @go="emit('go', $event)"
  />
  <DeckDialog
    v-else-if="s.panel"
    :key="s.panel"
    drawer
    :title="title"
    @dismiss="back"
  >
    <div ref="stack" class="stack">
      <template v-if="s.panel === 'layout'">
        <p>
          {{
            t(
              "工作台有项目后，优先打开哪一组记录？",
              "Which list should open first on the workbench?",
            )
          }}
        </p>
        <div>
          <DeckChoice
            :model-value="s.layout.first"
            @update:model-value="prefer($event, s.layout.compact)"
            :options="labels"
            :label="t('优先展示', 'Show first')"
          />
        </div>
        <label
          ><input
            type="checkbox"
            :checked="s.layout.compact"
            @change="prefer(s.layout.first, !s.layout.compact)"
          />
          {{ t("使用紧凑列表", "Use compact lists") }}</label
        >
        <p class="muted">
          {{
            s.storageError
              ? t(
                  "暂时无法保存布局，仅本次有效。",
                  "Storage unavailable. This layout applies for the current session.",
                )
              : t(
                  "工作台即时预览。临时切换页签不会更改首选。",
                  "Changes appear immediately. Switching tabs does not change this preference.",
                )
          }}
        </p>
      </template>
      <template v-else-if="s.panel === 'requestHistory' && online">
        <p v-if="!s.decisions.length">
          {{
            t(
              "还没有处理过请求。关闭此面板可返回待处理列表。",
              "No decisions yet. Close this panel to return to pending requests.",
            )
          }}
        </p>
        <div v-for="r of s.decisions" :key="r.id" class="line">
          <div>
            <strong>{{ r.title }}</strong><small
              >{{ r.project }} · {{ r.source }}</small
            >
          </div>
          <b>{{
            r.approved
              ? t("已允许一次", "Allowed once")
              : t("已拒绝", "Declined")
          }}</b>
        </div>
      </template>
      <template v-else-if="s.panel === 'projects'">
        <p v-if="s.loading" role="status">{{ t("正在核对本机项目…", "Checking local projects…") }}</p>
        <p v-else-if="s.readError" role="alert">
          {{ s.readError }}<Btn @click="readProjects(sourceRoot)">{{ t("重试", "Retry") }}</Btn>
        </p>
        <p v-else-if="missingSource" role="alert">{{ t("找不到来源项目，请重新选择。", "Source project unavailable. Select another project.") }}</p>
        <p v-else-if="!projects.length">
          {{ t("还没有登记本机项目。", "No local projects registered.") }}
        </p>
        <div v-if="!s.readError && !s.loading" class="lines">
          <button
            v-for="p in projects"
            :key="key(p.id)"
            class="entry"
            :data-origin="key(p.id)"
            @click="remember('projects', key(p.id)); project(p.id)"
          >
            <Folder /><span
              >{{ p.name }}<small>{{ p.path }}</small></span
            ><ChevronRight />
          </button>
        </div>
        <Btn @click="s.panel = 'register'"
          ><FolderPlus />{{ t("登记本机项目", "Register local project") }}</Btn
        >
      </template>
      <template v-else-if="s.panel === 'project' && item">
        <h3>{{ item.name }}</h3>
        <code>{{ item.path || t("目录已失效", "Directory unavailable") }}</code>
        <div v-if="item.branch" class="inline">
          <GitBranch />{{ item.branch }}
        </div>
        <Btn
          @click="
            s.panel = undefined;
            emit('go', 'overview', item.root);
          "
          >{{ t("进入工作区总览", "Open workspace overview") }}<ChevronRight
        /></Btn>
        <hr />
        <h3>{{ t("项目任务", "Project tasks") }}</h3>
        <p v-if="!related.length">
          {{
            t(
              "还没有任务。可以从一次本机检查开始。",
              "No tasks yet. Start with a local check.",
            )
          }}
        </p>
        <div class="lines">
          <button
            v-for="row in related"
            :key="row.branch"
            class="entry"
            :data-origin="row.branch"
            @click="remember('project', row.branch); showTask(row)"
          >
            <SquareTerminal /><span
              >{{ row.title
              }}<small>{{ status(row) }} · {{ tool(row) }}</small></span
            ><ChevronRight />
          </button>
        </div>
        <Btn kind="primary" @click="newTask(item.root)"
          ><Plus />{{ t("新建任务", "New task") }}</Btn
        >
      </template>
      <template v-else-if="s.panel === 'task' && task">
        <h3>{{ task.title }}</h3>
        <p>
          {{ projectName(task) }} · {{ tool(task) }} · {{ time(task.updated) }}
        </p>
        <p>{{ task.branch }}</p>
        <div class="between">
          <strong>{{ status(task) }}</strong><b>{{
            task.phase === "completed"
              ? "100%"
              : task.phase === "pending"
                ? "0%"
                : t("进度未知", "Progress unknown")
          }}</b>
        </div>
        <p>
          {{
            task.codex
              ? t(
                  "仅限这次执行。开始时核对工作副本和登录状态。重启后不会自动执行。",
                  "This run only. The copy and sign-in are checked at start. Restarting does not launch the task.",
                )
              : t(
                  "手动编辑。开始、暂停和完成只更新这条工作记录，不启动或停止外部程序。",
                  "Manual editing. Starting, pausing and completing update only this record, without controlling external programs.",
                )
          }}
        </p>
        <hr />
        <h3>{{ t("执行范围", "Scope") }}</h3>
        <code>{{ task.path }}</code>
        <h3>{{ t("结果", "Results") }}</h3>
        <p class="result">
          {{
            task.result ||
            (task.phase === "completed"
              ? t(
                  "已标记完成，请在独立工作副本中查看结果。",
                  "Marked complete. Inspect the separate working copy.",
                )
              : t("暂无已确认结果。", "No confirmed result yet."))
          }}
        </p>
        <Actions detail :task="task" />
        <p v-if="s.error" role="alert">{{ s.error }}</p>
      </template>
      <p v-else role="alert">
        {{
          t(
            "记录已变化，请关闭后刷新。",
            "The record changed. Close and refresh.",
          )
        }}
      </p>
    </div>
    <template #actions
      ><Btn v-if="origins.length" kind="quiet" @click="back">{{ t("返回上一级", "Back") }}</Btn>
      <Btn @click="s.panel = undefined">{{
        t("关闭", "Close")
      }}</Btn></template
    >
  </DeckDialog>
</template>
<style scoped>
.stack,
.entry span {
  overflow-wrap: anywhere;
  min-width: 0;
}
.result {
  white-space: pre-wrap;
}
</style>
