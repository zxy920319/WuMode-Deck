<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { FolderOpen } from "@lucide/vue";
import { DeckButton as Btn, DeckDialog, DeckNotice } from "./design";
import { displayMessage } from "./messages";
import { useDiscovery, key, t, localTask } from "./discoveryState";
const emit = defineEmits<{ complete: []; go: [id: string] }>();
const { state: s, projects, load } = useDiscovery();
const d = s.draft;
const busy = ref(false),
  error = ref(""),
  field = ref(""),
  auto = ref(false),
  tool = ref(""),
  once = ref(false),
  touched = ref(false);
const chosen = computed(() =>
  projects.value.find((p) => key(p.root) === key(d.root)),
);
const valid = computed(
  () =>
    !!(
      d.selection &&
      d.repo &&
      d.parent &&
      d.title.trim() &&
      (!auto.value || (tool.value === "Codex" && once.value))
    ),
);
watch(
  () => [
    d.title,
    d.repo,
    d.parent,
    d.selection,
    key(d.root),
    auto.value,
    tool.value,
  ],
  () => {
    once.value = false;
    error.value = "";
  },
  { flush: "sync" },
);
async function run(kind: string, fn: () => Promise<void>) {
  if (busy.value || document.hidden) return;
  busy.value = true;
  field.value = kind;
  error.value = "";
  try {
    await fn();
  } catch (e) {
    once.value = false;
    error.value =
      typeof e === "string"
        ? displayMessage(e)
        : t(
            "未确认操作，请检查后再试。",
            "Action unconfirmed. Review before retrying.",
          );
  } finally {
    busy.value = false;
  }
}
function select(event: Event) {
  const value = (event.target as HTMLSelectElement).value;
  d.root = projects.value.find((p) => key(p.root) === value)?.root;
  d.repo = "";
  d.parent = "";
  d.selection = 0;
}
async function repository(root?: number[]) {
  field.value = "repo";
  const reply = await localTask({ kind: "repository", root: root ?? null });
  if (!reply?.id || !reply.message) throw Error();
  d.root = root;
  d.repo = reply.message;
  d.parent = "";
  d.selection = reply.id;
}
async function destination() {
  once.value = false;
  if (!d.selection) await repository(d.root);
  field.value = "parent";
  const reply = await localTask({
    kind: "destination",
    selection: d.selection,
  });
  if (!reply?.id || !reply.message) throw Error();
  d.parent = reply.message;
  d.selection = reply.id;
}
function check() {
  tool.value = "";
  once.value = false;
  if (auto.value)
    void run("tool", async () => {
      const result = await localTask({ kind: "check_codex" });
      if (result?.message === "Codex") tool.value = "Codex";
    });
}
function leave() {
  if (busy.value) return;
  once.value = false;
  s.panel = undefined;
}
async function create() {
  if (!valid.value || busy.value) return;
  const title = d.title.trim();
  await run("create", async () => {
    const request = {
      kind: "create",
      title,
      selection: d.selection,
      codex: auto.value,
      once: once.value,
    };
    once.value = false;
    const saved = await localTask(request);
    if (!saved?.message || !saved.ended) throw Error();
    Object.assign(d, {
      title: "",
      root: undefined,
      repo: "",
      parent: "",
      selection: 0,
    });
    await load();
    s.tab = 0;
    s.taskId = saved.message;
    s.remoteReceipt = false;
    s.receipt = t("已创建", "Created") + " · " + title;
    s.panel = undefined;
    emit("complete");
  });
}
</script>
<template>
  <DeckDialog :title="t('新建任务', 'New task')" @dismiss="leave">
    <div class="stack">
      <p>
        {{
          t(
            "选择一个 Git 仓库，Deck 会在独立目录中创建工作副本。你可以手动编辑。",
            "Choose a Git repository. Deck will create a separate working copy for manual editing.",
          )
        }}
      </p>
      <label class="dk-field"
        >{{ t("Git 仓库", "Git repository") }}
        <select
          data-initial
          :value="key(d.root)"
          :disabled="busy"
          @change="select"
          :aria-invalid="field === 'repo' && !!error"
        >
          <option value="">
            {{
              !d.root && d.repo
                ? d.repo
                : t("请选择 Git 主仓库", "Choose a Git repository")
            }}
          </option>
          <option
            v-for="p in projects"
            :key="key(p.id)"
            :disabled="!p.path"
            :value="key(p.root)"
          >
            {{ p.name }} · {{ p.path }}
          </option>
        </select>
      </label>
      <Btn :disabled="busy" @click="run('repo', () => repository())"
        ><FolderOpen />{{
          t("选择其他 Git 仓库", "Browse for a Git repository")
        }}</Btn
      >
      <code v-if="d.repo || chosen?.path">{{ d.repo || chosen?.path }}</code>
      <label class="dk-field"
        >{{ t("独立存放目录", "Separate destination") }}
        <button
          type="button"
          class="dk-button dk-secondary"
          :disabled="busy"
          :aria-invalid="field === 'parent' && !!error"
          @click="run('parent', destination)"
        >
          <FolderOpen />{{
            d.parent || t("选择存放目录", "Choose destination")
          }}
        </button>
      </label>
      <small v-if="d.parent">{{ d.parent }}\task-…</small>
      <label class="dk-field"
        >{{ t("任务内容", "Task description") }}
        <input
          v-model="d.title"
          maxlength="80"
          :disabled="busy"
          :placeholder="
            t(
              '例如，排查同步失败的原因',
              'For example, investigate a sync failure',
            )
          "
          @blur="touched = true"
          :aria-invalid="touched && !d.title.trim()"
        />
      </label>
      <small v-if="touched && !d.title.trim()" role="alert">{{
        t("请填写任务内容。", "Enter a task description.")
      }}</small>
      <label
        ><input
          type="checkbox"
          v-model="auto"
          :disabled="busy"
          @change="check"
        />
        {{ t("交给工具执行", "Run with a tool") }}</label
      >
      <template v-if="auto">
        <label class="dk-field"
          >{{ t("已登录的工具", "Signed-in tools") }}
          <select
            v-model="tool"
            :disabled="!tool || busy"
            @change="once = false"
          >
            <option v-if="!tool" value="">
              {{
                busy
                  ? t("核验中…", "Checking…")
                  : t("暂无已核验工具", "No verified tools")
              }}
            </option>
            <option v-else value="Codex">Codex</option>
          </select>
        </label>
        <div v-if="!tool && !busy" class="flow">
          <Btn @click="check">{{ t("重新核验", "Check again") }}</Btn>
          <Btn
            kind="quiet"
            @click="
              leave();
              emit('go', 'tools');
            "
            >{{ t("管理 AI 工具", "Manage AI tools") }}</Btn
          >
        </div>
        <label
          ><input type="checkbox" v-model="once" :disabled="!tool || busy" />
          {{
            t(
              "仅允许本次在独立工作副本中读写",
              "Allow read and write access to this working copy once",
            )
          }}</label
        >
      </template>
      <DeckNotice>{{
        t(
          "确认后从已提交版本建立独立工作副本，不改原仓库工作文件，不自动执行、提交或推送。",
          "Confirm to create a copy of the committed version. Original working files stay unchanged. No automatic execution, commits or pushes.",
        )
      }}</DeckNotice>
      <p v-if="error" role="alert">{{ error }}</p>
    </div>
    <template #actions>
      <Btn :disabled="busy" @click="leave">{{ t("取消", "Cancel") }}</Btn>
      <Btn kind="primary" :disabled="!valid" :busy="busy" @click="create">{{
        t("创建工作副本", "Create working copy")
      }}</Btn>
    </template>
  </DeckDialog>
</template>
<style scoped>
.stack,
.dk-field,
.dk-field > * {
  min-width: 0;
  max-width: 100%;
  overflow-wrap: anywhere;
}
.dk-field button {
  white-space: normal;
  height: auto;
}
</style>
