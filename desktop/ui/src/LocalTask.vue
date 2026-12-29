<script setup lang="ts">
import { tr, displayMessage, language } from "./messages";
import { computed, nextTick, ref, onBeforeUnmount } from "vue";
import { estimateWork } from "./estimate";
import { restoreFocus } from "./focus";
import { invoke } from "@tauri-apps/api/core";
type Answer = {
  request: string;
  cursor: number[];
  tool: string;
  ticket: string;
  project: string;
};
const props = defineProps<{ answers?: Answer[] }>();
const source = ref<Answer>();
const panel = ref<HTMLDetailsElement>();
const beginButton = ref<HTMLButtonElement>();
const duration = ref<HTMLSelectElement>();
const selection = ref<{id:number; message:string}>();
const projectRoot = ref<number[]>();
const checking = ref(false);
const readiness = ref("");
async function start(root?:number[]) {
  if (!panel.value) return;
  panel.value.open = true;
  if (!busy.value && id.value===undefined) {
    if (selection.value) end("");
    projectRoot.value = root?.slice();
  } else if (root) status.value = "请先结束上一次任务";
  await nextTick();
  (agentSelect.value ?? beginButton.value)?.focus();
}
defineExpose({start});
async function choose(useProject: boolean) {
  if (busy.value || id.value!==undefined || document.hidden) return;
  const token=++seq;
  busy.value=true;
  selection.value=undefined;
  status.value="";
  if (!useProject) projectRoot.value=undefined;
  try {
    const result = await invoke<{id:number;message:string}>("local_task", {
      request:{kind:"choose",root:projectRoot.value ?? null},
    });
    if (token!==seq) return;
    if (!result?.id || !result.message) throw Error();
    selection.value=result;
  } catch (e) {
    if (token===seq) status.value=typeof e==="string" ? e : "请重新选择目录";
  } finally {
    if (token===seq) {
      busy.value=false;
      await nextTick();
      (duration.value ?? beginButton.value)?.focus();
    }
  }
}
function createCopy() {
  window.dispatchEvent(new CustomEvent("deck-go",{detail:{page:"new-task",projectRoot:projectRoot.value?.slice()}}));
}
function settings() {
  window.dispatchEvent(new CustomEvent("deck-go",{detail:"tools"}));
}
async function inspect() {
  if (checking.value || busy.value) return;
  const type=agent.value;
  const token=seq;
  checking.value=true;
  readiness.value="";
  try {
    const result=await invoke<{tool:string;status:string}>("inspect_install",{tool:type,action:"default"});
    if (type!==agent.value || token!==seq) return;
    readiness.value = result?.tool===type && ["verified","path_verified"].includes(result.status)
      ? "已核验工具文件。请在原工具确认登录状态。" : "尚未核实安装，请到工具设置检查。";
  } catch {
    if (type===agent.value && token===seq) readiness.value="尚未核实安装，请到工具设置检查。";
  } finally { checking.value=false; }
}
const agentSelect = ref<HTMLSelectElement>();
function cancel() {
  end(id.value===undefined && !busy.value ? "已取消选择，未创建工作树。" : undefined);
  void restoreFocus(() => beginButton.value);
}
const prompt = ref("");
const estimate = computed(() => estimateWork(prompt.value));
const promptLength = () => new TextEncoder().encode(prompt.value).length;
async function fill(request: string) {
  const row = props.answers?.find((a) => a.request === request);
  if (
    !row ||
    busy.value ||
    text.value ||
    id.value === undefined ||
    action.value === "remove"
  )
    return;
  const token = ++seq;
  busy.value = true;
  try {
    const saved = await invoke<Answer & { pending: boolean; answer: string }>(
      "selected_answer",
      { cursor: row.cursor },
    );
    if (token !== seq) return;
    if (
      saved.pending ||
      !saved.answer ||
      saved.request !== row.request ||
      saved.project !== row.project ||
      saved.ticket !== row.ticket ||
      saved.tool !== row.tool ||
      saved.cursor.join() !== row.cursor.join() ||
      new TextEncoder().encode(saved.answer).length > 65536
    )
      throw Error();
    text.value = saved.answer;
    source.value = row;
    status.value =
      "已载入原文，请检查内容并自行填写目标路径。修改文字后将作为手动草稿。";
  } catch {
    if (token === seq) status.value = "结果未确认或超过 64 KiB，未载入。";
  } finally {
    if (token === seq) busy.value = false;
  }
}
const id = ref<number>(),
  task = ref(false),
  busy = ref(false),
  action = ref("add"),
  agent = ref<"codex" | "dsh" | "agy" | "grok" | "codebuddy">("codex"),
  agentName = () =>
    agent.value === "dsh"
      ? "DeepSeek Harness"
      : agent.value === "agy"
        ? "Antigravity"
        : agent.value === "grok"
          ? "Grok"
          : agent.value === "codebuddy"
            ? "CodeBuddy"
            : "Codex",
  name = ref(""),
  text = ref(""),
  location = ref(""),
  status = ref("");
let seq = 0,
  timer = 0;
function end(note = "授权已结束。工作树与分支保留。") {
  const active = busy.value || id.value !== undefined || !!selection.value;
  selection.value = undefined;
  readiness.value = "";
  ++seq;
  clearTimeout(timer);
  busy.value = false;
  id.value = undefined;
  prompt.value = "";
  source.value = undefined;
  name.value = text.value = location.value = "";
  task.value = false;
  action.value = "add";
  status.value = note;
  if (active)
    void invoke("end_local_task").catch(
      () => (status.value = "请关闭应用以确保授权结束。"),
    );
}
function hide() {
  if (document.hidden) end();
}
document.addEventListener("visibilitychange", hide);
onBeforeUnmount(() => {
  document.removeEventListener("visibilitychange", hide);
  end();
});
async function run(
  review = false,
  operation?: "install" | "remove_tree" | "codex" | "dsh" | "agy" | "grok" | "codebuddy" | "latest_codex",
) {
  if (busy.value || document.hidden) return;
  const token = ++seq,
    starting = id.value === undefined;
  const origin = document.activeElement;
  busy.value = true;
  status.value = "";
  const request =
    operation === "latest_codex"
      ? { kind: operation }
      : operation === "codex" || operation === "dsh" || operation === "agy" || operation === "grok" || operation === "codebuddy"
        ? { kind: operation, id: id.value, prompt: prompt.value }
        : operation
          ? { kind: operation, id: id.value }
          : review
            ? { kind: "review_stale" }
            : starting
              ? { kind: "begin", task: task.value, selection:selection.value?.id }
              : {
                  kind: "edit",
                  ...(source.value ? { source: source.value.cursor } : {}),
                  id: id.value,
                  name: name.value,
                  action: action.value,
                  text: action.value === "remove" ? "" : text.value,
                };
  try {
    const result = await invoke<{
      id: number;
      message: string;
      ended: boolean;
    }>("local_task", { request });
    if (token !== seq) return;
    if (operation === "latest_codex") {
      status.value = result.message;
      return;
    }
    if (result.ended) {
      end(
        result.message +
          (operation === "remove_tree"
            ? "。授权已结束。"
            : "。单次授权已结束。"),
      );
      void restoreFocus(() => beginButton.value);
      return;
    }
    if (starting) {
      selection.value=undefined;
      id.value = result.id;
      location.value = result.message;
      timer = window.setTimeout(
        () => end("授权到期，请重新建立任务。"),
        900000,
      );
    } else {
      status.value = result.message;
      if (operation) return;
      text.value = name.value = "";
      source.value = undefined;
      action.value = "add";
    }
  } catch (e) {
    if (token === seq) {
      end(typeof e==="string" ? e : "未确认操作，授权已结束。请核对目录、Git 登记和备份。");
      void restoreFocus(() => beginButton.value);
    }
  } finally {
    if (token === seq) {
      busy.value = false;
      void restoreFocus(() => starting && id.value !== undefined
        ? agentSelect.value
        : origin instanceof HTMLElement ? origin : undefined);
    }
  }
}
</script>
<template>
  <details ref="panel" data-local-task @toggle="!($event.target as HTMLDetailsElement).open && end()">
    <summary>{{ tr('新建本机任务') }}</summary>
    <button v-if="id===undefined && !selection" type="button" :disabled="busy" @click="createCopy">{{ language()==="en-US" ? "Create a separate working copy" : "创建独立工作副本" }}</button>
    <p>{{ tr(' 从可信仓库的当前提交创建独立分支。可手动编辑，或另行授权 Codex、 DeepSeek Harness、Antigravity、Grok 或 CodeBuddy 在新工作树中执行一次任务。 ') }}</p>
    <fieldset :disabled="busy">
      <template v-if="id === undefined">
        <button ref="beginButton" data-choose @click="choose(!!projectRoot)">{{ projectRoot ? tr('使用所选本机项目并选择存放目录…') : tr('选择仓库与存放目录…') }}</button>
        <button v-if="projectRoot" @click="choose(false)">{{ tr('改选其他仓库') }}</button>
        <template v-if="selection">
        <p style="white-space:pre-wrap">{{ selection.message }}</p>
        <p>{{ tr('将从当前提交创建 codex/task-… 分支和独立目录，不带未提交修改，不推送。可只建树，创建前会核对完整路径。') }}</p>
        <label
          >{{ tr('文件操作授权 ') }}<select ref="duration" v-model="task">
            <option :value="false">{{ tr('仅一次') }}</option>
            <option :value="true">{{ tr('本次任务期间允许，最长 15 分钟') }}</option>
          </select></label
        >
        <p>{{ tr(' 选择主仓库下已有的 ') }}<code>.wumode/worktrees</code>{{ tr(' 目录可建立受托工作树。此操作仅建树，不授权删除。 ') }}</p>
        <button data-begin @click="run()">{{ tr('核对并创建工作树…') }}</button>
        </template>
        <button data-latest-codex @click="run(false, 'latest_codex')">{{ tr(' 查看上次工作树回答 ') }}</button>
        <details>
          <summary>{{ tr('工作树登记异常') }}</summary>
          <button data-stale @click="run(true)">{{ tr(' 逐条核对超过七天的缺失工作树登记… ') }}</button>
        </details>
      </template>
      <template v-else>
        <p>{{ location }}</p>
        <label
          >{{ tr('执行工具') }}<select ref="agentSelect" v-model="agent" @change="readiness=''" :aria-label="tr('工作树执行工具')">
            <option value="codex">Codex</option>
            <option value="dsh">DeepSeek Harness</option>
            <option value="agy">Antigravity</option>
            <option value="grok">Grok</option>
            <option value="codebuddy">CodeBuddy</option>
          </select></label
        >
        <p>{{ tr('本机执行需单独授权。受托开发预算不适用，费用按所选工具账号计算。取消执行会保留已建工作树。') }}</p>
        <div>
          <button type="button" :disabled="checking" @click="inspect">{{ tr('检查安装') }}</button>
          <button type="button" @click="settings">{{ tr('检查工具与登录设置') }}</button>
          <span role="status" v-if="readiness">{{ displayMessage(readiness) }}</span>
        </div>
        <label
          >{{ tr('交给 ') }}{{ displayMessage(agentName()) }}{{ tr(' 的任务') }}<textarea
            data-codex-task
            v-model="prompt"
            rows="3"
            maxlength="1500"
            :placeholder="tr('描述要修改的内容和验收要求')"
          />
        </label>
        <small>{{ tr('{0} / 1500 字节', promptLength()) }}</small>
        <details v-if="prompt.trim()" open data-estimate>
          <summary>{{ tr('运行前估算工作量') }}</summary>
          <template v-if="estimate">
            <strong>{{ tr('约 {0}–{1} 分钟 · {2}–{3}k Token', estimate.rounds * 5, estimate.high * 15, estimate.rounds * 5, estimate.high * 20) }}</strong>
            <p>{{ tr('每两句任务描述算一步，共 {0} 步。', estimate.units) }}
              <span v-if="estimate.risk">{{ tr('涉及高风险或跨系统操作，增加两轮验证。') }}</span>
            </p>
            <small>{{ tr('按 {0}–{1} 轮、每轮 5–15 分钟和 5–20k Token 粗估。模型、上下文和重试会影响结果。', estimate.rounds, estimate.high) }}</small>
          </template>
          <p v-else>{{ tr('任务细节不足，暂时无法可靠估算。可直接运行。') }}</p>
        </details>
        <button
          data-run-codex
          :disabled="!prompt.trim() || promptLength() > 1500"
          @click="run(false, agent)"
        >{{ tr('核对后运行一次 {0}…', displayMessage(agentName())) }}</button>
        <button data-install-deps @click="run(false, 'install')">{{ tr(' 根据锁文件安装依赖… ') }}</button>
        <button data-remove-tree @click="run(false, 'remove_tree')">{{ tr(' 移除本次工作树，保留分支… ') }}</button>
        <p>{{ tr('只支持现有目录内的小型文本文件。覆盖或撤下时原件保留在工作树外。') }}</p>
        <select
          :aria-label="tr('文件操作')"
          v-model="action"
          @change="
            text = '';
            source = undefined;
          "
        >
          <option value="add">{{ tr('新增') }}</option>
          <option value="replace">{{ tr('覆盖') }}</option>
          <option value="remove">{{ tr('撤下') }}</option>
        </select>
        <input
          v-model="name"
          :aria-label="tr('任务文件相对路径')"
          placeholder="src/demo.ts"
        />
        <label v-if="answers?.length && action !== 'remove' && !text"
          >{{ tr('引用已送达的任务回答 ') }}<select
            data-source
            @change="fill(($event.target as HTMLSelectElement).value)"
          >
            <option value="">{{ tr('选择回答，仅载入文本…') }}</option>
            <option
              v-for="row in answers"
              :key="row.request"
              :value="row.request"
            >
              {{ row.tool }} · {{ row.ticket }} · {{ row.request }}
            </option>
          </select>
        </label>
        <p v-if="source">{{ tr('来源 {0} · {1}', source.tool, source.request) }}</p>
        <textarea
          @input="source = undefined"
          v-if="action !== 'remove'"
          v-model="text"
          spellcheck="false"
          maxlength="65536"
          rows="8"
          :aria-label="tr('完整新内容')"
        />
        <button
          data-apply
          :disabled="!name || (!text && action !== 'remove')"
          @click="run()"
        >{{ tr(' 核对并确认本次变更… ') }}</button>
      </template>
    </fieldset>
    <button v-if="busy || selection || id !== undefined" data-end @click="cancel">{{ tr(' 取消并结束授权 ') }}</button>
    <p role="status" style="white-space: pre-wrap">
      {{ busy ? tr('正在核对或执行，可取消…') : displayMessage(status) }}
    </p>
  </details>
</template>
<style scoped>
fieldset {
  border: 0;
  display: grid;
  gap: 10px;
  min-width: 0;
}
details {
  overflow-wrap: anywhere;
  margin: 12px 0;
}
textarea {
  width: 100%;
  font-family: monospace;
}
</style>
