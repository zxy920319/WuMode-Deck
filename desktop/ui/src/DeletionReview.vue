<script setup lang="ts">
import { computed, ref, onMounted, onUnmounted } from "vue";
import { folderKey } from "./folderProjects";
import { History, ChevronRight, ShieldCheck } from "@lucide/vue";
import { invoke } from "@tauri-apps/api/core";
import { displayMessage, language, tr } from "./messages";
import {
  knownProject,
  nonBlank,
  reviewKnown,
  type DeletionReview,
  type GrantCheck,
} from "./storageReview";

const text = (zh:string,en:string) => language()==="en-US" ? en : zh;
const props = defineProps<{
  policies: boolean;
  folder?: string;
  size: (n: number | null) => string;
}>();
const emit = defineEmits<{ navigate: [id: string]; ready: [] }>();
type FileRecords = {
  holds: { relative: string; phase: string; at: number; bytes: number }[];
  recoverable?: { relative: string; bytes: number }[];
  audit?: { action: string; object: string; at: number; outcome: string }[];
};
type History = {
  history: {
    path: string;
    kind?: string;
    time: number;
    bytes: number;
    failed?: boolean;
    skipped?: boolean;
    pending?: boolean;
  }[];
};
const loading = ref(false),
  review = ref<DeletionReview>(),
  files = ref<FileRecords>(),
  history = ref<History>();
const uncertain = computed(() =>
  props.policies
    ? !reviewKnown(review.value)
    : !Array.isArray(files.value?.holds) ||
      !Array.isArray(history.value?.history),
);
const scheduleKnown = computed(
  () =>
    typeof review.value?.scheduled === "boolean" &&
    typeof review.value.paused === "boolean" &&
    typeof review.value.running === "boolean" &&
    Number.isInteger(review.value.hour) &&
    review.value.hour >= 0 &&
    review.value.hour < 24,
);
const paths = computed(() =>
  Array.isArray(review.value?.roots) &&
  (!review.value.scheduled || review.value.roots.length > 0) &&
  review.value.roots.every(nonBlank)
    ? review.value.roots
    : undefined,
);
const all = ref(false);
function matches(path?: string) {
  return !props.folder || all.value || (!!path && folderKey(path).startsWith(folderKey(props.folder)));
}
const links = computed(() => [
  ...(Array.isArray(review.value?.projects) ? review.value.projects : []).map(
    (row) => ({ row, budget: false }),
  ),
  ...(Array.isArray(review.value?.budgets) ? review.value.budgets : []).map(
    (row) => ({ row, budget: true }),
  ),
].filter(({row})=>matches(row?.repo)));
function reason(row: GrantCheck, budget: boolean) {
  if (!knownProject(row, budget)) return tr("未核对");
  if (row.status === "unapproved") return tr("未授权 · 不执行");
  if (!scheduleKnown.value || !paths.value) return tr("当前是否执行未知");
  if (!review.value?.scheduled || review.value.paused)
    return tr("已授权 · 巡检暂停或关闭，不执行");
  switch (row.status) {
    case "outside":
      return tr("已授权 · 不在巡检范围，不执行");
    case "protected":
      return tr("已授权 · 已保护或暂时保留，跳过");
    case "under":
      return tr("已授权 · 未触及空间阈值，不执行");
    case "waiting":
      return tr("已授权 · 尚未到期或未满足保留条件，不执行");
    case "ready":
      return tr("已授权 · 已达到条件，空闲巡检时复核后执行");
    default:
      return tr("当前是否执行未知");
  }
}
function condition(row: GrantCheck, budget: boolean) {
  if (!knownProject(row, budget) || !row.grant?.automatic) return "";
  const g = row.grant;
  return budget
    ? tr(
        "缓存预算 · 闲置 {0} 小时 · {1}",
        g.hours,
        [
          g.cap && tr("缓存超过 {0}", props.size(g.cap)),
          g.reserve && tr("磁盘可用低于 {0}", props.size(g.reserve)),
        ]
          .filter(Boolean)
          .join(tr(" 或 ")),
      )
    : tr(
        "项目收尾 · 完工且闲置 {0} 小时 · 每种保留 {1} 个任务版本 · {2}",
        g.hours,
        g.keep,
        g.types!.map((t) => displayMessage(t)).join(" / "),
      );
}
const records = computed(() => {
  const held =
    files.value?.holds.map((h) => ({
      path: h.relative,
      time: h.at,
      bytes: h.bytes,
      text:
        h.phase === "held"
          ? tr("隔离中 · 可核对后恢复")
          : tr("操作中断 · 恢复前需核对"),
    })) ?? [];
  const downloads =
    files.value?.recoverable?.map((h) => ({
      path: h.relative,
      time: 0,
      bytes: h.bytes,
      text: tr("已清除 · 可重新下载"),
    })) ?? [];
  const removed =
    files.value?.audit
      ?.filter(
        (a) =>
          ["low", "purge", "expire"].includes(a.action) &&
          a.outcome === "verified",
      )
      .map((a) => ({
        path: a.object,
        time: a.at,
        bytes: undefined,
        text: tr("永久移除 · 无法恢复"),
      })) ?? [];
  const workspace =
    history.value?.history.map((r) => ({
      path: r.path,
      time: r.time,
      bytes: r.bytes,
      text:
        r.failed || r.skipped || r.pending
          ? tr("未完成或待核对")
          : [
                "Rust 构建缓存",
                "Go 构建缓存",
                "Python 字节码",
                "npm 依赖",
                "开发工具缓存",
              ].includes(r.kind ?? "")
            ? tr("缓存已清除 · 可重建")
            : tr("永久移除 · 无法恢复"),
    })) ?? [];
  return [...held, ...workspace, ...removed, ...downloads].filter(r=>matches(r.path)).sort(
    (a, b) => b.time - a.time,
  );
});
let timer = 0,
  live = true;
onUnmounted(() => {
  live = false;
  clearTimeout(timer);
});
async function read() {
  if (loading.value) return;
  loading.value = true;
  review.value = undefined;
  files.value = undefined;
  history.value = undefined;
  try {
    const request = props.policies
      ? invoke<DeletionReview>("deletion_summary")
      : Promise.all([
          invoke<FileRecords>("cleanup_records").catch(() => undefined),
          invoke<History>("worktree_patrol", { action: "history" }).catch(
            () => undefined,
          ),
        ] as const);
    const data = await Promise.race([
      request,
      new Promise<never>((_, reject) => {
        timer = window.setTimeout(() => reject(Error("timeout")), 6000);
      }),
    ]);
    if (!live) return;
    if (Array.isArray(data)) {
      if (Array.isArray(data[0]?.holds)) files.value = data[0];
      if (Array.isArray(data[1]?.history)) history.value = data[1];
    } else if (data) review.value = data;
  } catch {
    /* Unknown is distinct from a confirmed disabled plan. */
  } finally {
    clearTimeout(timer);
    if (live) {
      loading.value = false;
      emit("ready");
    }
  }
}
onMounted(read);
</script>
<template>
  <div v-if="folder" data-review-folder>
    <strong>{{ folder }}</strong>
    <p>{{ policies ? text("全局开关适用于全部常用目录，包括以后添加的目录。下方按路径筛选独立项目规则。","Global cleanup includes future saved folders. Project rules are filtered by path.") :
      text("按完整路径筛选。只有相对路径的记录请查看全部。记录大小不等于实际释放量。","Only full paths can be matched. Show all for relative paths. Sizes are not freed space.") }}</p>
    <button class="link" data-all-records @click="all=!all">{{ all ? text("仅此目录","This folder only") : text("查看全部","Show all") }}</button>
    · {{ policies ? links.length : records.length }} {{ text("条","entries") }}
  </div>
  <div class="review-heading">
    <strong><ShieldCheck />{{ tr("只读核对") }}</strong>
    <button class="link" data-recheck :disabled="loading" @click="read">
      {{ loading ? tr("核对中…") : tr("重新核对") }}
    </button>
  </div>
  <p v-if="uncertain && !loading" role="alert">
    {{
      policies
        ? tr("未能完整读取规则，当前是否执行未知。请重新核对，勿按已关闭处理。")
        : tr("记录未能完整读取，请重新核对。")
    }}
  </p>
  <template v-if="policies">
    <div class="rule-summary">
      <div class="rule">
        <strong>{{ tr("全局自动删除") }}</strong>
        <b :class="{ enabled: review?.global === true }">{{
          typeof review?.global === "boolean"
            ? review.global
              ? tr("已开启")
              : tr("已关闭")
            : tr("未核对")
        }}</b>
      </div>
      <div class="rule">
        <span>{{ tr("自动巡检") }}</span
        ><span v-if="scheduleKnown && review">
          {{
            !review.scheduled
              ? tr("已关闭")
              : review.paused
                ? tr("已暂停")
                : review.running
                  ? tr("运行中")
                  : tr("已开启")
          }}
          <template v-if="review.scheduled">
            ·
            {{
              tr(
                "每天 {0}:00 后盘点，工作区每小时空闲时巡检",
                String(review.hour).padStart(2, "0"),
              )
            }}</template
          > </span
        ><span v-else>{{ tr("未核对") }}</span>
      </div>
      <div class="rule">
        <span>{{ tr("受影响目录") }}</span>
        <span v-if="paths"
          >{{ tr("{0} 个常用目录", paths.length)
          }}<template v-if="paths.length">
            · {{ paths.join(" · ") }}</template
          ></span
        ><span v-else>{{ tr("范围未知") }}</span>
      </div>
    </div>
    <div>
      <h3>{{ tr("项目独立授权") }}</h3>
      <p>{{ tr("巡检不授予删除权限。项目独立授权不受全局开关控制。") }}</p>
    </div>
    <div>
      <div v-for="({ row, budget }, i) in links" :key="i" class="rule project">
        <strong>{{ row?.repo || tr("范围未知") }}</strong>
        <span
          >{{ reason(row, budget)
          }}<small>{{ condition(row, budget) }}</small></span
        >
      </div>
      <p v-if="!review?.projects || !review?.budgets">{{ tr("未核对") }}</p>
      <p v-else-if="!links.length">{{ tr("没有可核对的项目授权记录。") }}</p>
    </div>
    <p>{{ text("手动永久删除只删所选工作树目录，保留分支。自动回收按授权和合并证据复核目录及本地分支，跳过受保护项，不删除远端分支。远端离线时合并状态未知，本机检查通过不能代替合并证据。","Manual permanent removal keeps branches. Authorized automation rechecks merge evidence for folders and local branches, skips protected items and never deletes remote branches. Local checks cannot prove a merge while offline.") }}</p>
    <button
      class="entry"
      data-storage-link="restore"
      @click="emit('navigate', 'restore')"
    >
      <History /><span>{{ tr("查看回收记录") }}</span
      ><ChevronRight />
    </button>
  </template>
  <template v-else>
    <p>
      {{
        tr("隔离文件可核对后恢复，清除的缓存可重建。永久移除的文件无法恢复。")
      }}
    </p>
    <div v-if="records.length">
      <div class="rule project" v-for="(r, i) in records" :key="i">
        <bdi
          >{{ r.path
          }}<small v-if="r.time">{{
            new Date(r.time * 1000).toLocaleString(language())
          }}</small></bdi
        >
        <span
          >{{ r.text
          }}<small v-if="r.bytes != null">{{ size(r.bytes) }}</small></span
        >
      </div>
    </div>
    <p v-else-if="!uncertain && !loading">
      {{ tr("暂无回收记录。隔离或清除文件后，可在这里查看处理结果。") }}
    </p>
    <button class="entry" data-storage-link="treeRestore" @click="emit('navigate','treeRestore')">
      <History /><span>{{ text("恢复暂存工作树","Restore a staged worktree") }}
      <small>{{ text("暂存不释放空间。选择本地暂存目录或原目录核验即可，无需联网核对 PR。","Staging frees no space. Verify the local staged or original folder without a remote PR check.") }}</small></span><ChevronRight />
    </button>
    <button
      data-storage-link="cleanup"
      class="entry"
      @click="emit('navigate', 'cleanup')"
    >
      <History /><span
        >{{ tr("前往清理与恢复")
        }}<small>{{ tr("在「恢复与记录」中选择文件并核对。") }}</small></span
      ><ChevronRight />
    </button>
  </template>
</template>
<style scoped>
[data-review-folder] strong { font-size: 14px; overflow-wrap: anywhere; }
.review-heading,
.review-heading strong,
.rule {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}
.review-heading strong {
  color: #177153;
  font-size: 13px;
  font-weight: 600;
}
.review-heading .link {
  font-weight: 600;
  font-size: 13px;
}
.rule-summary + div p {
  margin-top: 4px;
}
.rule-summary + div h3 {
  font-size: 14px;
}
.rule-summary {
  padding: 0 16px;
  border-radius: 10px;
  background: #f6f5f9;
}
.rule strong,
.rule b,
.rule span,
.rule bdi {
  font-size: 13px;
  color: #31283e;
}
.rule span:last-child {
  color: #625a73;
}
.rule b.enabled {
  color: #177153;
}
.rule {
  min-height: 44px;
  padding: 8px 0;
  box-sizing: border-box;
  gap: 16px;
}
.rule + .rule {
  border-top: 1px solid #e8e4ef;
}
.rule > *:first-child {
  flex: none;
  max-width: 45%;
}
.rule > *:last-child {
  min-width: 0;
  text-align: right;
}
.rule small {
  display: block;
  color: #686277;
}
.project {
  font-size: 13px;
}
.project strong {
  font-weight: 500;
}
</style>
