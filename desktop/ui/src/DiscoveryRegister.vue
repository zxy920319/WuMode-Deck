<script setup lang="ts">
import { computed, ref, nextTick, onMounted } from "vue";
import { Folder, FolderPlus, Check } from "@lucide/vue";
import { DeckButton as Btn, DeckDialog } from "./design";
import { displayMessage } from "./messages";
import {
  useDiscovery,
  key,
  same,
  t,
  basename,
  projectIndex,
} from "./discoveryState";
const emit = defineEmits<{ complete: [] }>();
const { state: s, projects, load } = useDiscovery();
type FolderItem = { id: number[]; path: string; registered: boolean };
const picked = ref<FolderItem>(),
  name = ref(""),
  error = ref(""),
  busy = ref(false),
  input = ref<HTMLInputElement>(),
  list = ref<HTMLElement>();
const available = computed(() => {
  const rows: FolderItem[] = projects.value
    .filter((p) => p.path)
    .map((p) => ({ id: p.root, path: p.path, registered: true }));
  for (const c of s.choices)
    if (c.label && !rows.some((p) => same(p.path, c.label!)))
      rows.push({ id: c.id, path: c.label, registered: false });
  if (picked.value && !rows.some((p) => same(p.path, picked.value!.path)))
    rows.push(picked.value);
  return rows;
});
const first = computed(() => available.value.findIndex((p) => !p.registered));
const fieldError = computed(() =>
  !name.value.trim()
    ? t("请填写项目名称。", "Enter a project name.")
    : projects.value.some(
          (p) => p.name.toLowerCase() === name.value.trim().toLowerCase(),
        )
      ? t(
          "项目名称已存在，请更换名称。",
          "Project name already exists. Choose another.",
        )
      : name.value.trim().length > 60
        ? t("项目名最长 60 字符。", "Use up to 60 characters.")
        : "",
);
function choose(row: FolderItem) {
  if (row.registered) return;
  picked.value = row;
  name.value = basename(row.path).slice(0, 60).replace(/[\uD800-\uDBFF]$/, "");
  error.value = "";
  nextTick(() => input.value?.focus());
}
onMounted(async () => {
  if (!s.ready) await load();
  await nextTick();
  list.value?.querySelector<HTMLElement>("button:not(:disabled)")?.focus();
});
async function browse() {
  if (busy.value) return;
  busy.value = true;
  error.value = "";
  try {
    const v = await projectIndex({ kind: "browse" });
    if (!v.picked || !v.candidate) throw Error();
    s.items = v.items;
    s.choices = v.choices;
    if (
      projects.value.some(
        (p) => same(p.path, v.candidate!) || key(p.root) === key(v.picked),
      )
    ) {
      picked.value = undefined;
      error.value = t(
        "此目录已登记，请另选。",
        "Already registered. Choose another directory.",
      );
      return;
    }
    choose({ id: v.picked, path: v.candidate, registered: false });
  } catch (e) {
    error.value =
      typeof e === "string"
        ? displayMessage(e)
        : t("目录不可用，请重试。", "Directory unavailable. Try again.");
  } finally {
    busy.value = false;
  }
}
async function save() {
  if (busy.value || !picked.value || fieldError.value) return;
  busy.value = true;
  error.value = "";
  try {
    const title = name.value.trim(),
      v = await projectIndex({
        kind: "register",
        name: title,
        root: picked.value.id,
      });
    if (
      !v.picked ||
      !v.items?.some(
        (p) => !p.archived && key(p.root) === key(v.picked) && p.name === title,
      )
    )
      throw Error();
    s.items = v.items;
    s.choices = v.choices;
    s.tab = 0;
    await load();
    s.remoteReceipt = false;
    s.receipt = t("已登记", "Registered") + " · " + title;
    s.panel = undefined;
    emit("complete");
  } catch (e) {
    error.value =
      typeof e === "string"
        ? displayMessage(e)
        : t(
            "未确认登记，请刷新后重试。",
            "Registration unconfirmed. Refresh and retry.",
          );
    await load();
  } finally {
    busy.value = false;
  }
}
</script>
<template>
  <DeckDialog
    drawer
    :title="t('登记本机项目', 'Register local project')"
    @dismiss="!busy && (s.panel = undefined)"
  >
    <div class="stack">
      <p>
        {{
          t(
            "选中一个目录就可以保存项目。不扫描，也不改动原文件。",
            "Only the project name and location are saved. No scan or changes to your files.",
          )
        }}
      </p>
      <div class="lines" ref="list">
        <button
          v-for="(f, i) in available"
          :key="key(f.id)"
          class="entry"
          :data-initial="i === first || undefined"
          :aria-pressed="same(picked?.path ?? '', f.path)"
          :disabled="busy || f.registered"
          @click="choose(f)"
        >
          <Folder /><span
            >{{ basename(f.path) }}<small>{{ f.path }}</small></span
          ><small v-if="f.registered">{{ t("已登记", "Registered") }}</small
          ><Check v-else-if="same(picked?.path ?? '', f.path)" />
        </button>
        <Btn
          :data-initial="first < 0 || undefined"
          :disabled="busy"
          @click="browse"
          ><FolderPlus />{{ t("选择目录", "Choose directory") }}</Btn
        >
      </div>
      <label v-if="picked" class="dk-field"
        >{{ t("项目名称", "Project name")
        }}<input
          ref="input"
          v-model="name"
          maxlength="60"
          :disabled="busy"
          @input="error = ''"
          :aria-invalid="!!(fieldError || error)"
          :aria-describedby="fieldError || error ? 'register-error' : undefined"
          @keydown.enter.prevent="save"
      /></label>
      <p
        v-if="error || (picked && fieldError)"
        role="alert"
        id="register-error"
      >
        {{ error || fieldError }}
      </p>
    </div>
    <template #actions>
      <Btn :disabled="busy" @click="s.panel = undefined">{{
        t("取消", "Cancel")
      }}</Btn>
      <Btn
        kind="primary"
        :busy="busy"
        :disabled="!picked || !!fieldError"
        @click="save"
        >{{ t("仅保存项目", "Save project only") }}</Btn
      >
    </template>
  </DeckDialog>
</template>
<style scoped>
.entry span {
  min-width: 0;
  overflow-wrap: anywhere;
}
.entry svg,
.entry > small {
  flex-shrink: 0;
}
</style>
