<script setup lang="ts">
import { tr, displayMessage, language } from "./messages";
import { computed, nextTick, ref, watch, onBeforeUnmount } from "vue";
import { invoke } from "@tauri-apps/api/core";
import DuplicateCheck from "./DuplicateCheck.vue";
import { folderKey, type ProjectHit } from "./folderProjects";
import { useDiscovery } from "./discoveryState";
const home=useDiscovery();
const props = defineProps<{
  scan: number | null;
  hits?: ProjectHit[];
  stale?: boolean;
  partial?: boolean;
  content?: boolean;
  scanning?: boolean;
}>();
const emit = defineEmits<{ folder:[string]; refresh: []; added: [] }>();
const hasRoot = computed(
  () =>
    !!data.value?.choices.some(
      (c) => c.label && c.id.join() === root.value?.join(),
    ),
);
type Revision = { id: number[]; version: number };
type Project = Revision & { location?:string; scoped?:boolean; name: string; root: number[]; archived: boolean };
type Page = {
  files: { path: string; bytes: number; duplicate: boolean }[];
  folders: { name: string; files: number; bytes: number }[];
  device: string;
  change: { added: number; removed: number; delta: number } | null;
  more: boolean;
};
type View = {
  items: Project[];
  choices: { label: string | null; id: number[] }[];
  page: Page | null;
  picked?: number[];
};
const data = ref<View>(),
  busy = ref(false),
  error = ref(""),
  root = ref<number[] | null>(null),
  name = ref(""),
  rev = ref<Revision | null>(null),
  filter = ref(""),
  offset = ref(0),
  mode = ref("files");
const unchanged = computed(
  () =>
    !!data.value?.items.some(
      (p) =>
        !p.archived &&
        p.id.join() === rev.value?.id.join() &&
        p.version === rev.value?.version &&
        p.root.join() === root.value?.join() &&
        p.name === name.value,
    ),
);
const separate = computed(()=>data.value?.items.find(p=>!p.scoped&&p.location&&p.id.join()===rev.value?.id.join()&&p.root.join()===root.value?.join())?.location);
let generation = 0;
const section = ref<HTMLDetailsElement>();
const pick = ref<HTMLButtonElement>();
const notice = ref("");
async function registerProject() {
  if (!section.value) return;
  section.value.open = true;
  if (!data.value) await run("list");
  else select();
  await nextTick();
  (pick.value ?? section.value.querySelector("summary"))?.focus();
}
const owner = ref("");
const names = ref<Record<string,string>>({});
const maxShown = ref(20);
const en = computed(()=>language()==="en-US");
const candidates = computed(()=>{
  const known = new Map<string,Project>();
  const choices = new Map(data.value?.choices.map(c=>[c.id.join(),c.label]));
  for (const p of data.value?.items ?? []) {
    const path = p.location ?? choices.get(p.root.join());
    if (!p.archived && path) known.set(folderKey(path),p);
  }
  return (props.hits ?? []).filter(h=>!owner.value || owner.value===h.owner.id.join())
    .map(hit=>({hit,registered:known.get(folderKey(hit.path))}));
});
async function discovered(hit:ProjectHit, register:boolean) {
  if (busy.value || props.stale || !props.hits?.includes(hit)) return;
  const seq=++generation;
  busy.value=true;
  notice.value=error.value="";
  try {
    const result=await invoke<View>("project_index",{action:{kind:"discovered",
      scan:hit.scan,position:hit.index,owner:hit.owner.id,
      ...(register ? {name:(names.value[hit.path] ?? hit.path.split("\\").at(-1))?.trim()} : {})}});
    if (seq!==generation) return;
    data.value=result;
    if (register) {
      home.state.items=result.items;
      home.state.choices=result.choices;
      notice.value="已保存为本机项目。未启动扫描或绑定 Hub。";
    }
  } catch(e) {
    if(seq===generation) error.value=String(e);
  } finally {busy.value=false;}
}
defineExpose({
  // The navigation shortcut must not reset an existing selection or draft.
  showIndex(id="") {
    owner.value=id;
    maxShown.value=20;
    if (!section.value) return;
    section.value.open = true;
    if (!data.value && !busy.value) void run("list");
    const heading = section.value.querySelector("summary");
    heading?.focus({ preventScroll: true });
    heading?.scrollIntoView?.({ block: "start" });
  },
  registerProject,
  editing: computed(() => !!rev.value),
  updateChoices(choices: View["choices"]) {
    if (!data.value) return;
    data.value.choices = choices;
    if (!hasRoot.value) reset();
  },
});
watch(
  () => props.scan,
  () => {
    generation++;
    reset();
    error.value = "";
  },
);
function clear() {
  generation++;
  names.value={};
  data.value = undefined;
  error.value = "";
  select();
}
function select(item?: Project) {
  mode.value = "files";
  rev.value = item ? { id: item.id, version: item.version } : null;
  root.value = item?.root ?? null;
  name.value = item?.name ?? "";
  filter.value = "";
  reset();
}
function startTask() {
  if (!unchanged.value || !root.value || (!hasRoot.value && !separate.value)) return;
  window.dispatchEvent(new CustomEvent("deck-go", {detail:{page:"new-task",projectRoot:[...root.value]}}));
}
function reset() {
  offset.value = 0;
  if (data.value) data.value.page = null;
}
async function scanProject(id: number[]) {
  if (
    await invoke<boolean>("scan_choice", { id, hash: false, reconcile: false })
  )
    emit("refresh");
}
async function run(kind: string, start = 0, scanAfter = false) {
  if (busy.value || (["archive", "search"].includes(kind) && !unchanged.value))
    return;
  const seq = ++generation;
  busy.value = true;
  error.value = notice.value = "";
  reset();
  const action =
    kind === "save"
      ? { kind:"register", scoped:true, name: name.value, root: root.value, rev: rev.value }
      : kind === "archive"
        ? { kind, rev: rev.value }
        : kind === "search"
          ? {
              kind,
              query: {
                rev: rev.value,
                scan: props.scan,
                filter: filter.value,
                offset: start,
                folders: mode.value === "folders",
                duplicates: mode.value === "duplicates" && !!props.content,
              },
            }
          : { kind };
  try {
    if (kind === "add" && data.value) {
      const ids = data.value.choices.map((c) => c.id.join());
      const result = await invoke<View>("project_index", { action: { kind: "pick" } });
      if (seq !== generation || !data.value) return;
      const chosen = result.choices.find(c => c.id.join() === result.picked?.join());
      if (!chosen?.label) throw Error();
      data.value = result;
      root.value = chosen.id;
      if (!name.value) name.value = chosen.label.split(/[\\/]/).pop()?.slice(0,100) || "";
      if (ids.includes(chosen.id.join())) notice.value = "已选中现有目录，不会重复保存。";
      else emit("added");
      return;
    }
    if (kind === "scan" && root.value) {
      await scanProject(root.value);
      return;
    }
    const result = await invoke<View>("project_index", { action });
    if (seq !== generation) return;
    data.value = result;
    if(kind==="save"||kind==="archive"){
      home.state.items=result.items;
      home.state.choices=result.choices;
    }
    offset.value = start;
    if (kind === "save") {
      const saved = result.items.find(
        (p) =>
          !p.archived &&
          p.root.join() === root.value?.join() &&
          p.name === name.value &&
          (!rev.value || p.id.join() === rev.value.id.join()),
      );
      select(saved);
      if (saved && !scanAfter) notice.value = "已保存为本机项目。未启动扫描或绑定 Hub。";
      if (scanAfter && saved) await scanProject(saved.root);
    } else if (kind !== "search") select();
  } catch (e) {
    if (seq === generation) {
      error.value =
        String(e) +
        (kind === "search" || kind === "scan"
          ? "。请单独扫描项目目录。若目录已移动或被替换，请改绑或归档。"
          : "");
    }
  } finally {
    busy.value = false;
  }
}
function toggle(e: Event) {
  if ((e.target as HTMLDetailsElement).open && !data.value && !busy.value) void run("list");
}
function hide() {
  if (document.hidden) clear();
  else if (section.value?.open && !busy.value) void run("list");
}
document.addEventListener("visibilitychange", hide);
onBeforeUnmount(() => {
  clear();
  document.removeEventListener("visibilitychange", hide);
});
</script>
<template>
  <details ref="section" data-projects @toggle="toggle">
    <summary>{{ tr('本机项目与索引') }}</summary>
    <p>{{ tr('选择目录并保存为本机项目。无需先扫描，Hub 绑定需另行操作。归档保留实际文件。') }}</p>
    <p role="status" v-if="notice">{{ displayMessage(notice) }}</p>
    <button :disabled="busy" @click="run('list')">{{ tr('刷新登记') }}</button>
    <p v-if="error" role="alert">{{ displayMessage(error) }}</p>
    <section v-if="data && (hits?.length || owner)" data-discovered>
      <div class="inv-bar">
        <h3>{{ en ? "From frequent folders" : "常用目录中的项目" }} · {{ candidates.length }}</h3>
        <button v-if="owner" class="inv-link" @click="emit('folder',owner)">{{ en ? "Back to folder" : "返回常用目录" }}</button>
        <button v-if="owner" class="inv-link" @click="owner=''">{{ en ? "All folders" : "全部目录" }}</button>
      </div>
      <p v-if="!candidates.length">{{ en ? "No candidates in this result. Check the folder or scan it separately." : "当前结果中没有候选，可返回核对目录或单独补扫。" }}</p>
      <p v-else>{{ en ? "Local scan results. Registration only saves a location." : "来自本机扫描。登记只保存项目名称和位置。" }}</p>
      <div v-for="{hit,registered} in candidates.slice(0,maxShown)" :key="hit.path" class="discovered-row">
        <bdi>{{ hit.path }}</bdi>
        <small>{{ displayMessage(hit.marker) }} · {{ en ? "Scan" : "扫描" }} #{{ hit.scan }} ·
          <button class="inv-link" @click="emit('folder',hit.owner.id.join())">{{ hit.owner.label }}</button>
        </small>
        <div class="inv-buttons">
          <button class="outline" :disabled="busy || stale" @click="discovered(hit,false)">{{ en ? "Locate" : "定位" }}</button>
          <button v-if="registered" class="inv-link" @click="select(registered)">{{ en ? "Registered" : "已登记" }} · {{ registered.name }}</button>
          <template v-else>
            <input :aria-label="(en?'Project name ':'项目名称 ')+hit.path" maxlength="60"
              :value="names[hit.path] ?? hit.path.split('\\').at(-1)" @input="names[hit.path]=($event.target as HTMLInputElement).value" />
            <button class="outline" data-register-hit :disabled="busy || stale" @click="discovered(hit,true)">{{ en ? "Register location" : "仅登记位置" }}</button>
          </template>
        </div>
      </div>
      <button v-if="candidates.length>maxShown" class="inv-link" @click="maxShown+=20">{{ en ? "More" : "显示更多" }}</button>
    </section>
    <fieldset v-if="data" :disabled="busy">
      <div class="tools">
        <button @click="select()">{{ tr('新建') }}</button>
        <button
          v-for="p in data.items"
          :key="p.id.join()"
          :disabled="p.archived"
          @click="select(p)"
        >
          {{ p.name }} ·
          {{
            p.id
              .slice(0, 4)
              .map((n) => n.toString(16).padStart(2, "0"))
              .join("")
          }}
          · v{{ p.version }}{{ p.archived ? tr(' 已归档') : "" }}
        </button>
      </div>
      <div class="tools">
        <input
          v-model="name"
          maxlength="100"
          :placeholder="tr('项目名称')"
          @input="reset"
        />
        <button ref="pick" @click="run('add')">{{ tr('添加目录') }}</button>
        <select v-model="root" @change="reset">
          <option :value="null">{{ tr('选择已保存目录') }}</option>
          <option
            v-for="c in data.choices"
            :key="c.id.join()"
            :value="c.id"
            :disabled="!c.label"
          >
            {{ displayMessage(c.label) || tr('不可读') }}
          </option>
        </select>
        <button :disabled="!hasRoot || !name.trim()" @click="run('save')">
          {{ rev ? tr('更新登记') : tr('保存登记为本机项目') }}
        </button>
        <button
          :disabled="scanning || !hasRoot || !name.trim()"
          @click="run('save', 0, true)"
        >{{ tr(' 保存并扫描 ') }}</button>
        <button v-if="rev" :disabled="!unchanged" @click="run('archive')">{{ tr(' 归档 ') }}</button>
      </div>
      <p v-if="rev && !unchanged">{{ tr('请先保存登记，或重新选择原项目后查询。') }}</p>
      <div v-if="rev && separate">
        <p>{{ separate }} · {{ language()==='en-US' ? 'Location only. Bind a saved directory before scanning.' : '仅登记位置。如需扫描，请另行选择常用目录并更新登记。' }}</p>
        <button type="button" :disabled="!unchanged" @click="startTask">{{ tr('新建本机任务') }}</button>
      </div>
      <p v-if="rev && !hasRoot && !separate" role="alert">{{ tr(' 登记目录已失效，请选择其他目录改绑并保存，或归档项目。 ') }}</p>
      <p v-if="rev && unchanged && hasRoot && scan">{{ tr(' 当前快照 #{0}{1}，仅可查询匹配的单项目范围。 ', scan, partial ? tr(' · 部分完成') : "") }}</p>
      <div v-if="rev && unchanged && hasRoot" class="tools">
        <button type="button" @click="startTask">{{ tr('新建本机任务') }}</button>
        <button :disabled="scanning" @click="run('scan')">{{ tr('扫描此项目') }}</button>
        <select
          v-model="mode"
          @change="
            filter = '';
            reset();
          "
        >
          <option value="files">{{ tr('文件') }}</option>
          <option value="folders">{{ tr('子目录') }}</option>
          <option value="duplicates">{{ tr('重复项') }}</option>
        </select>
        <input
          v-if="mode !== 'duplicates' || content"
          v-model="filter"
          :placeholder="mode === 'folders' ? tr('目录前缀，以反斜杠结尾') : tr('筛选文件路径')"
          @input="reset"
        />
        <button data-query :disabled="!scan || scanning" @click="run('search')">{{ tr(' 查询已登记范围 ') }}</button>
      </div>
      <template v-if="data.page && mode === 'duplicates' && !content && scan">
        <p>{{ tr('扫描 #{0} 未保存内容摘要。可单独授权核对本项目的重复文件。', scan) }}</p>
        <DuplicateCheck
          :id="scan"
          folder=""
          :models="false"
          :partial="!!partial"
          :size="(n) => (n == null ? '未知' : n.toLocaleString(language()) + ' 字节')"
          @close="reset"
        />
      </template>
      <template v-else-if="data.page">
        <p v-if="!data.page.files.length && !data.page.folders.length">{{ tr(' 没有匹配项 ') }}</p>
        <p>
          {{ data.page.device }}{{ tr(' · 扫描 #') }}{{ scan }}
          <span v-if="data.page.change"
            >{{ tr('新增 {0} · 移除 {1} · 变化 {2} 字节', data.page.change.added, data.page.change.removed, data.page.change.delta) }}</span
          ><span v-else>{{ tr('暂无可比较的基线') }}</span>
        </p>
        <ul>
          <li v-for="r in data.page.files" :key="r.path">
            {{ tr('{0} · {1} 字节{2}', r.path, r.bytes, r.duplicate ? tr(' · 重复项') : "") }}
          </li>
          <li v-for="r in data.page.folders" :key="r.name">
            {{ tr('{0} · {1} 项 · {2} 字节 ', r.name || tr('目录直属文件'), r.files, r.bytes) }}</li>
        </ul>
        <button :disabled="!offset" @click="run('search', offset - 50)">{{ tr(' 上一页 ') }}</button>
        <button :disabled="!data.page.more" @click="run('search', offset + 50)">{{ tr(' 下一页 ') }}</button>
      </template>
    </fieldset>
  </details>
</template>
<style scoped>
.discovered-row {display:grid; gap:4px; padding:10px 0; border-top:1px solid var(--dk-border,#e7e3ed); overflow-wrap:anywhere}
.discovered-row small {display:flex; align-items:center; flex-wrap:wrap; gap:6px}
.discovered-row .inv-link {white-space:normal; overflow-wrap:anywhere; text-align:left}
.discovered-row .inv-buttons {flex-wrap:wrap}
.discovered-row input {max-width:100%}
details {
  font-size: 14px;
  padding: 8px 0;
}
summary {
  cursor: pointer;
  color: #543794;
  font-weight: 600;
}
fieldset {
  border: 0;
  padding: 0;
  min-width: 0;
}
select {
  max-width: 320px;
}
ul {
  max-height: 230px;
  overflow: auto;
  overflow-wrap: anywhere;
}
</style>
