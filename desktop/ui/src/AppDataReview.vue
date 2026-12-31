<script setup lang="ts">
import { tr, displayMessage, language } from "./messages";
import RelatedFeatures from "./RelatedFeatures.vue";
import { computed, ref, watch } from "vue";
import { invoke } from "@tauri-apps/api/core";

type Row = {
  token: string;
  path: string;
  kind: string;
  estimate: number;
  compact: boolean;
  files: number;
  detail: string;
};
type Issue = { path: string; reason: string };
type Budget = {
  tool: string;
  cap: number;
  hours: number;
  used: number;
  estimate: number;
  alert: boolean;
};
type Profile = { path: string; kind: string; bytes: number | null; reason: string };
type Temp = { project?: string;ticket?: string;run?: string;path: string; status: string; bytes: number | null; delta: number | null };
type Preview = { temp?: Temp[]; profiles?: Profile[]; rows: Row[]; skipped: Issue[]; budgets?: Budget[] };
type Outcome = { done: { bytes: number }[]; failed: Issue[] };
defineProps<{ disabled: boolean; format: (bytes: number) => string }>();
const emit = defineEmits<{ refreshed: []; lock: [value:boolean] }>();
const scan = ref<Preview>();
const result = ref<Outcome>();
const pending = ref("");
watch(pending, value => emit("lock",!!value));
const error = ref("");
const selected = ref<string[]>([]);
const rows = computed(() => scan.value?.rows ?? []);
const issues = computed(() => result.value?.failed ?? scan.value?.skipped ?? []);
const alerts = computed(() => scan.value?.budgets?.filter(b => b.alert).length ?? 0);
const edit = ref<Budget>();
async function saveBudget() {
  const b = edit.value;
  if (!b || pending.value) return;
  error.value = "";
  pending.value = "正在保存预算…";
  try {
    await invoke("worktree_manager", {
      action: "appdata_budget", values: [b.tool, JSON.stringify({ cap: b.cap, hours: b.hours })],
    });
    scan.value = undefined;
    selected.value = [];
    edit.value = undefined;
  } catch (e) {
    error.value = String(e);
    return;
  } finally {
    pending.value = "";
  }
  await run(false);
}
const total = (list: Row[]) => list.reduce((n, r) => n + r.estimate, 0);
const amount = computed(() => total(rows.value.filter(r => selected.value.includes(r.token))));

async function run(clean: boolean) {
  if (pending.value) return;
  pending.value = clean ? "正在清理所选内容…" : "正在核对编译输出、数据库和文件哈希…";
  error.value = "";
  try {
    if (!clean) {
      const next = await invoke<Preview>("worktree_manager", { action: "appdata_scan", values: [] });
      selected.value = selected.value.filter(token=>next.rows.some(r=>r.token===token));
      edit.value = undefined;
      result.value = undefined;
      scan.value = next;
      return;
    }
    const response = await invoke<Outcome | null>("worktree_manager", {
      action: "appdata_clean", values: [...selected.value],
    });
    if (response) {
      result.value = response;
      scan.value = undefined;
      selected.value = [];
      emit("refreshed");
    } else error.value="已取消，未清理任何项目。";
  } catch (e) {
    error.value = String(e);
  } finally {
    pending.value = "";
  }
}
</script>

<template>
  <section class="app-data" :aria-label="tr('AppData 清理')" data-ux="appdata">
    <div class="top">
      <strong>{{ tr('AppData 清理') }}</strong>
      <button type="button" class="outline" :disabled="disabled || !!pending" @click="run(false)">
        {{ result || scan ? tr('复扫 AppData') : tr('扫描 AppData') }}
      </button>
    </div>
    <p>{{ tr('手动清理开发缓存、已完成的升级包、临时编译产物、历史版本和重复模型，整理盘点库。全程本机核验。') }}</p>
    <p v-if="!scan && !pending">{{ language()==="en-US" ? "No cleanup started. Settings and credentials are excluded." : "尚未清理。保留用户配置和凭据。" }}</p>
    <p v-if="pending" role="status">{{ displayMessage(pending) }}</p>
    <p v-if="error" role="alert">{{ displayMessage(error) }}</p>
    <p v-if="result" role="status">{{ tr(' 完成 {0} 项 · 核实回收 {1} · 未完成 {2} 项 ', result.done.length, displayMessage(format(result.done.reduce((s, r) => s + r.bytes, 0))), result.failed.length) }}</p>
    <template v-if="scan && !pending">
      <details v-if="scan.temp?.length">
        <summary>{{ tr('Agent 临时目录') }} · {{ scan.temp.length }}</summary>
        <p>{{ tr('与上次盘点比较逻辑大小。外部目录只显示变化，不据此判断归属或清理。') }}</p>
        <p v-for="dir in scan.temp" :key="dir.path">
          <b>{{ tr(dir.status) }}</b> · {{ dir.bytes == null ? tr('大小未知') : format(dir.bytes) }}
          · {{ dir.delta == null ? tr('暂无对照') : (dir.delta < 0 ? '−' : '+') + format(Math.abs(dir.delta)) }}
          <small v-if="dir.run">{{dir.project}} · {{dir.ticket || dir.run}}</small>
          <small>{{ dir.path }}</small>
        </p>
      </details>
      <details v-if="scan.profiles?.length">
        <summary>{{ tr('迁移资料与测试实例') }} · {{ scan.profiles.length }}</summary>
        <p>{{ tr('只可勾选下方已核验的测试浏览器目录，其他实例保留。') }}</p>
        <p v-for="profile in scan.profiles" :key="profile.path">
          <b>{{ tr(profile.kind) }}</b> · {{ profile.bytes == null ? tr('大小未知') : format(profile.bytes) }}
          · {{ tr(profile.reason) }}<small>{{ profile.path }}</small>
        </p>
      </details>
      <details v-if="scan.budgets?.length" class="budgets" :open="alerts > 0">
        <summary>{{ tr('全局工具缓存预算 · {0}', alerts ? tr('{0} 项超出预算', displayMessage(alerts)) : tr('均在预算内')) }}</summary>
        <p>{{ tr('按上次写入时间判断闲置。保存预算后，定时巡检只提醒。手动勾选会清理该工具全部符合条件的闲置缓存。保留安装环境、共享依赖和占用中的文件。') }}</p>
        <div v-for="b in scan.budgets" :key="b.tool" class="budget-row">
          <div class="top">
            <span><b>{{ b.tool }}</b>{{ tr(' · 独占 ') }}{{ displayMessage(format(b.used)) }} / {{ b.cap }} MiB
              <strong v-if="b.alert">{{ tr(' · 超出预算') }}</strong>
              <small>{{ tr('闲置 {0} 小时 · 可回收 {1}', b.hours, displayMessage(format(b.estimate))) }}</small>
            </span>
            <button type="button" class="outline" :disabled="disabled" @click="edit = { ...b }">{{ tr('调整 {0}', b.tool) }}</button>
          </div>
          <form v-if="edit && edit.tool === b.tool" @submit.prevent="saveBudget">
            <label>{{ tr('预算 MiB ') }}<input v-model.number="edit.cap" type="number" min="1" max="1048576" required /></label>
            <label>{{ tr('闲置时间 ') }}<select v-model.number="edit.hours">
              <option v-for="h in [24, 72, 168]" :key="h" :value="h">{{ tr('{0} 小时', h) }}</option>
            </select></label>
            <button type="submit" class="outline" :disabled="disabled">{{ tr('保存并复扫') }}</button>
            <button type="button" class="outline" @click="edit = undefined">{{ tr('取消') }}</button>
          </form>
        </div>
      </details>
      <p v-if="!rows.length">{{ tr('本次没有符合规则的项目。') }}</p>
      <fieldset v-else :disabled="disabled">
        <div class="top">
          <label><input type="checkbox" :checked="selected.length === rows.length"
            :indeterminate="selected.length > 0 && selected.length < rows.length"
            @change="selected = ($event.target as HTMLInputElement).checked ? rows.map(r => r.token) : []" />{{ tr('全选 AppData {0} 项 · 预计 ', rows.length) }}{{ displayMessage(format(total(rows))) }}</label>
          <button type="button" class="primary" :disabled="!selected.length" @click="run(true)">{{ tr(' 核对 AppData 所选 {0} 项 · {1}', selected.length, displayMessage(format(amount))) }}
          </button>
        </div>
        <div class="choices">
          <label v-for="r in rows" :key="r.token" class="choice">
            <input v-model="selected" type="checkbox" :value="r.token" :aria-label="r.path" />
            <span><b>{{ displayMessage(r.kind) }}</b> {{ r.compact ? tr('· 整理数据库') : tr('· {0} 个文件', r.files) }}
              <small v-if="!r.compact">{{ tr('永久删除清单文件') }}</small><small>{{ r.path }}</small><small>{{ displayMessage(r.detail) }}</small></span>
            <b>{{ displayMessage(format(r.estimate)) }}</b>
          </label>
        </div>
      </fieldset>
    </template>
    <details v-if="issues.length">
      <summary>{{ tr('查看 {0} 项未处理原因', issues.length) }}</summary>
      <p v-for="item in issues" :key="item.path">{{ item.path }} · {{ displayMessage(item.reason) }}</p>
    </details>
    <RelatedFeatures page="appdata" />
  </section>
</template>

<style scoped>
.app-data {
  margin: 12px 0;
  padding: 12px 16px;
  border: 1px solid var(--wu-divider);
  border-radius: 10px;
  background: white;
  font-size: 14px;
  line-height: 1.5;
}
.top strong { font-size: 16px; }
.top button.outline {
  color: var(--wu-accent);
  border: 1px solid var(--wu-divider);
  padding: 6px 12px;
  font-size: 13px;
  font-weight: 600;
}
.top button.outline:hover:enabled { background: #f5f1fc; }
@media (max-height: 560px) {
  .app-data { margin: 6px 0 10px; padding: 7px 12px; }
  .app-data > p { font-size: 13px; margin: 2px 0 0; }
}
.budgets { margin: 12px 0; }
.budget-row { padding: 8px 0; border-top: 1px solid #80808035; }
.budget-row strong { color: var(--warning, currentColor); }
form { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; padding-top: 6px; }
form input { width: 7em; }
.top, .choice { display: flex; align-items: center; gap: 12px; justify-content: space-between; }
fieldset { margin: 10px 0 0; padding: 0; border: 0; min-width: 0; }
.choices { max-height: 360px; overflow-y: auto; margin-top: 8px; }
.choice { padding: 10px 6px; border-top: 1px solid #80808035; cursor: pointer; }
.choice span { flex: 1; min-width: 0; }
small, p { display: block; color: var(--muted); overflow-wrap: anywhere; margin: 4px 0; }
summary { cursor: pointer; }
</style>
