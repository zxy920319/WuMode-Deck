<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { language, tr } from "./messages";
import { useInventory } from "./inventory";
import ModelReview from "./ModelReview.vue";
import Publishers from "./Publishers.vue";
import RelatedFeatures from "./RelatedFeatures.vue";

const props = defineProps<{ embedded?: boolean }>();
const emit=defineEmits<{modelFolders:[]}>();
const store = useInventory();
const t = (zh: string, en: string) => (language() === "en-US" ? en : zh);
const categories: Record<string, string> = {
  model: "模型",
  model_disabled: "已停用",
  model_partial: "下载未完成",
  model_blob: "缓存候选",
};
const scan = computed(() => store.last);
type FileRow = { entry: number; path: string; category: string; bytes?: number };
type Directory = {
  path: string;
  kind: string;
  marker: string;
  models: number;
  flows: number;
};
const folders = ref(false),
  search = ref(""),
  offset = ref(0);
const loading = ref(false),
  failed = ref(false),
  omitted = ref(0);
const files = ref<FileRow[]>([]),
  groups = ref<Directory[]>([]);
const matches = computed(() =>
  groups.value.filter((g) =>
    (g.path + " " + g.marker)
      .toLowerCase()
      .includes(search.value.trim().toLowerCase()),
  ),
);
const page = computed(() => files.value.slice(0, 50));
const go = (detail: string) =>
  window.dispatchEvent(new CustomEvent("deck-go", { detail }));
function revealWorkflow() {
  folders.value=false;
}
defineExpose({ revealWorkflow });
// Use a separate page so the disk view keeps its filters and current selection.
watch([() => scan.value?.id, folders], () => {
  search.value = "";
  offset.value = 0;
});
watch(search, () => (offset.value = 0));
const retry = ref(0);
watch(
  [
    () => scan.value?.id,
    folders,
    () => (folders.value ? "" : search.value.trim()),
    offset,
    retry,
  ],
  async ([id, byFolder, filter, start], _, onCleanup) => {
    let stale = false;
    onCleanup(() => (stale = true));
    files.value = [];
    groups.value = [];
    failed.value = loading.value = false;
    omitted.value = 0;
    if (!id) return;
    loading.value = true;
    try {
      if (byFolder) {
        const data = await invoke<{ groups: Directory[]; omitted: number }>(
          "discover",
          { id },
        );
        if (!stale) {
          groups.value = data.groups.filter((g) => g.kind === "models");
          omitted.value = data.omitted;
        }
      } else {
        const data = await invoke<FileRow[]>("results", {
          id,
          models: true,
          filter,
          offset: start,
        });
        if (!stale) files.value = data;
      }
    } catch {
      if (!stale) failed.value = true;
    } finally {
      if (!stale) loading.value = false;
    }
  },
  { immediate: true },
);
</script>

<template>
  <section class="library" data-library data-ux="library">
    <h2 v-if="!props.embedded">{{ t("模型库", "Model library") }}</h2>
    <p v-if="scan">
      {{ t("扫描范围", "Scan scope") }} · #{{ scan.id }} ·
      {{ scan.ranges?.join(" · ") || t("未记录目录", "Folders unavailable") }}
      {{ scan.status === "partial" ? t("（部分结果）", " (partial)") : "" }}
    </p>
    <p v-else role="status" data-ux="workflow">
      {{
        t(
          "尚未加载扫描结果。请先扫描本机模型目录，再从「按文件查找」进入「核对工作流依赖」，检查缺少的模型。",
          "Scan a local model folder, then open Find files and check workflow dependencies for missing models.",
        )
      }}
    </p>
    <div class="actions">
      <button class="outline" data-model-folders @click="emit('modelFolders')">
        {{ t("跨盘选择模型目录","Choose model folders across drives") }}
      </button>
      <button class="outline" @click="go('scan')">
        {{ t("选择扫描目录", "Choose scan folder") }}
      </button>
      <button class="outline" @click="go('monitor')">
        {{ t("查看服务与驻留", "Check services and residency") }}
      </button>
    </div>
    <p>
      {{
        t(
          "文件存在只说明扫描时发现候选，无法判断服务是否运行。移除登记只移除位置，卸载驻留释放内存，删除权重会移除磁盘文件。",
          "A file candidate does not indicate a running service. Unregistering removes a location, unloading releases memory, and deleting weights removes files.",
        )
      }}
    </p>
    <template v-if="scan">
      <div v-if="!embedded" class="actions">
        <button
          class="outline"
          :aria-pressed="!folders"
          data-by-file
          @click="folders = false"
        >
          {{ t("按文件查找", "Find files") }}
        </button>
        <button
          class="outline"
          :aria-pressed="folders"
          data-by-folder
          @click="folders = true"
        >
          {{ t("按工具目录查找", "Find tool folders") }}
        </button>
        <input
          type="search"
          v-model="search"
          :aria-label="tr('搜索名称或目录')"
          :placeholder="tr('搜索名称或目录')"
        />
      </div>
      <p v-if="loading" role="status">{{ tr("正在读取…") }}</p>
      <p v-else-if="failed" role="alert">
        {{ t("未能加载本次扫描结果。", "Could not load this scan.") }}
        <button class="outline" @click="retry++">{{ tr("重试") }}</button>
      </p>
      <template v-else-if="!embedded">
        <p v-if="folders ? !matches.length : !files.length" role="status">
          {{
            search.trim() || offset
              ? t(
                  "没有匹配项，请调整搜索或切换查找方式。",
                  "No matches. Change your search or switch views.",
                )
              : folders
                ? t(
                    "未识别工具目录，请改按文件查找。",
                    "No tool folders identified. Try finding files.",
                  )
                : t(
                    "未识别模型文件，请改按工具目录查找。",
                    "No model files identified. Try finding tool folders.",
                  )
          }}
        </p>
        <p v-if="omitted">
          {{
            t(
              "目录结果已截断，请缩小范围后重扫。",
              "Directory results truncated. Narrow your scan.",
            )
          }}
        </p>
        <ul v-if="folders">
          <li v-for="group in matches" :key="group.path">
            {{ group.path }} · {{ group.marker }} · {{ tr("模型文件") }}
            {{ group.models }} · {{ tr("工作流") }} {{ group.flows }}
          </li>
        </ul>
        <ul v-else>
          <li v-for="row in page" :key="row.entry">
            {{ row.path }} · {{ tr(categories[row.category] || "候选") }}
            <template v-if="row.bytes!=null"> · {{ (row.bytes/1048576).toFixed(1) }} MiB</template>
          </li>
        </ul>
      </template>
      <div v-if="!folders && (offset || files.length > 50)" class="actions">
        <button
          class="outline"
          :disabled="loading || !offset"
          @click="offset -= 50"
        >
          {{ tr("上一页") }}
        </button>
        <span>{{ offset / 50 + 1 }}</span>
        <button
          class="outline"
          :disabled="loading || files.length <= 50"
          @click="offset += 50"
        >
          {{ tr("下一页") }}
        </button>
      </div>
      <p v-if="store.archived" data-ux="workflow">
        {{
          t(
            "历史结果只读，请返回最新扫描核对依赖。",
            "History is read-only. Return to the latest scan to review dependencies.",
          )
        }}
      </p>
      <template v-else-if="!folders">
        <p>
          {{
            t(
              "工作流依赖核对整次扫描。独立权重与实测只使用本页文件候选，最多 50 项。",
              "Workflow checks use this scan. Standalone weights and measurements use only the current page of up to 50 files.",
            )
          }}
        </p>
        <ModelReview
          :key="[scan.id, offset, search].join(':')"
          shortcuts
          :ranges="scan.ranges"
          :partial="scan.status === 'partial'"
          @rescan="emit('modelFolders')"
          :id="scan.id"
          :files="page"
          :content-check="scan.content_check ?? null"
        />
      </template>
    </template>
    <details v-else>
      <summary>{{ tr("公开发布者目录") }}</summary>
      <Publishers />
    </details>
    <RelatedFeatures v-if="!embedded" page="library" />
  </section>
</template>

<style scoped>
.library {
  overflow-wrap: anywhere;
  max-width: 980px;
  margin: 0 auto 20px;
}
.actions {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  align-items: center;
}
[aria-pressed="true"] {
  background: #ece8fb;
  border-color: #7360bb;
  color: #473390;
}
input {
  max-width: 100%;
  padding: 8px;
  border: 1px solid #c8c3d6;
  border-radius: 6px;
}
ul {
  max-height: 220px;
  overflow: auto;
  padding-left: 22px;
}
li {
  padding: 4px 0;
}
</style>
