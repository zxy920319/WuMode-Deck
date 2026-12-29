<script lang="ts">
import { tr, displayMessage, language } from "./messages";
import { ref, computed } from "vue";
import { windowSession } from "./scanSession";
import { invoke } from "@tauri-apps/api/core";
import ToolInstances from "./ToolInstances.vue";
const tools = {
  codex: "Codex",
  dsh: "DSH",
  agy: "AGY",
  grok: "Grok",
  codebuddy: "CodeBuddy",
  claude: "Claude",
  gemini: "Gemini",
  opencode: "OpenCode",
};
const labels = {
  verified: "安装文件已核验 · 支持单轮和取消",
  path_verified: "已核验 PATH 命令与无头开关",
  unverified: "未找到匹配的安装或完整性核验失败",
  unsupported: "暂无已核验版本，安装状态未知",
  missing: "尚未选择候选文件",
  disabled: "已停用",
  changed: "文件已变更或不可访问，请重新选择",
  wrapper: "已记录包装器指纹，未验证调用目标，禁止执行",
  candidate: "已核对文件指纹，版本与执行能力未验证",
};
type Finding = {
  tool: string;
  status: keyof typeof labels;
  source: string;
  version: string | null;
};
const useInstallations = windowSession(() => ({
  tool: ref<keyof typeof tools>("codex"),
  results: ref<Record<string, Finding>>({}),
  busy: ref(false),
  error: ref(false),
}));
</script>
<script setup lang="ts">
const { tool, results, busy, error } = useInstallations();
const finding = computed(() => results.value[tool.value]);
async function check(action: "default" | "select" | "recheck") {
  if (busy.value) return;
  error.value = false;
  const selected = tool.value;
  busy.value = true;
  try {
    const result = await invoke<Finding | null>("inspect_install", {
      tool: tool.value,
      action,
    });
    if (!result) return;
    if (result.tool !== selected || !Object.hasOwn(labels, result.status))
      throw Error();
    results.value[selected] = result;
  } catch {
    error.value = true;
  } finally {
    busy.value = false;
  }
}
const panel=ref<HTMLDetailsElement>();
defineExpose({
  async locate(id:string){
    if (!Object.hasOwn(tools,id) || !panel.value || busy.value) return;
    tool.value=id as keyof typeof tools;
    panel.value.open=true;
    panel.value.scrollIntoView?.({block:"nearest"});
    await check("select");
  }
});
</script>
<template>
  <details class="install" ref="panel">
    <summary>{{ tr("本机工具检查") }}</summary>
    <p>
      {{
        tr(
          " 这里只检查安装文件，不检查登录状态。手动选择的文件仅用于本次核验，不改变任务使用的工具。 ",
        )
      }}
    </p>
    <p>{{ language() === "en-US" ? "Sign in through the CLI. A verified installation does not grant task execution. Select the tool and authorize each task separately." : "请在对应命令行工具登录。安装核验通过后仍需为任务选择工具并单独授权执行。" }}</p>
    <div class="actions">
      <select
        v-model="tool"
        :aria-label="tr('检查工具')"
        :disabled="busy"
        @change="error = false"
      >
        <option v-for="(label, id) in tools" :key="id" :value="id">
          {{ displayMessage(label) }}
        </option>
      </select>
      <button class="outline" :disabled="busy" @click="check('default')">
        {{ tr(" 检查默认安装 ") }}
      </button>
      <button class="outline" :disabled="busy" @click="check('select')">
        {{ tr(" 选择候选程序 ") }}
      </button>
      <button class="outline" :disabled="busy" @click="check('recheck')">
        {{ tr(" 复核候选文件 ") }}
      </button>
    </div>
    <p role="status" v-if="busy">{{ tr("正在检查 {0}…", tools[tool]) }}</p>
    <p role="status" v-else-if="error">
      {{ tr(" 检查未完成。请确认文件名与工具匹配，且位于可访问的本机目录。 ") }}
    </p>
    <p role="status" v-if="finding">
      {{ tools[tool] }} · {{ finding.source }} {{ finding.version }} ·
      {{ displayMessage(labels[finding.status]) }}
    </p>
  </details>
  <ToolInstances :tools="tools" :finding="finding" />
</template>
<style scoped>
.install {
  margin: 12px 0;
  padding: 12px 16px;
  border: 1px solid #8794ab55;
  border-radius: 10px;
  font-size: 14px;
}
summary {
  cursor: pointer;
  font-weight: 600;
}
.actions {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
}
p {
  line-height: 1.55;
}
</style>
