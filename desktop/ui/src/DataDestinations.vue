<script setup lang="ts">
import { ref, watch } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { language, tr } from "./messages";
import { useAnalysisSources, type SourceChoice } from "./analysisSources";

const props = defineProps<{ revision: string; review: string; hub: boolean; base:string; analysis:string }>();
const t = (zh: string, en: string) => (language() === "en-US" ? en : zh);
const expanded = ref(false);
const cpu = useAnalysisSources("cpu-analysis.model");
const space = useAnalysisSources("space-map.model");
const local = ref({ inventory: "", review: "" });
const pending = ref(false),
  failed = ref(false);
const retry = ref(0);
function route(source: typeof cpu) {
  if (pending.value) return tr("正在读取…");
  if (failed.value) return t("读取失败，请重试", "Read failed. Retry.");
  const match = source.choices.value.find(
    (c) => c.id === source.preferred.value,
  );
  if (!match)
    return source.saved.value
      ? tr("原偏好不可用，请重新选择。")
      : tr("尚未选择模型");
  return [
    match.label,
    tr(match.destination),
    source.saved.value ? tr("此功能默认") : tr("跟随 AI 设置"),
  ].join(" · ");
}
watch([expanded, () => props.revision, retry], async ([open], _, onCleanup) => {
  let stale = false;
  onCleanup(() => (stale = true));
  if (!open) return;
  failed.value = false;
  pending.value = true;
  async function read(purpose: "inventory" | "review") {
    try {
      const result = await invoke<{
        config: { name: string; endpoint: { port: number } };
      } | null>("local_analysis_sources", { purpose, refresh: false });
      return result
        ? result.config.name + " · 127.0.0.1:" + result.config.endpoint.port
        : tr("尚未选择模型");
    } catch {
      return t("读取失败，请重试", "Read failed. Retry.");
    }
  }
  const [list, inventory, review] = await Promise.all([
    invoke<SourceChoice[]>("analysis_sources").catch(() => null),
    read("inventory"),
    read("review"),
  ]);
  if (stale) return;
  failed.value = !Array.isArray(list);
  cpu.load(list ?? []);
  space.load(list ?? []);
  local.value = { inventory, review };
  pending.value = false;
});
</script>
<template>
  <details
    data-destinations
    @toggle="expanded = ($event.target as HTMLDetailsElement).open"
  >
    <summary>
      {{ t("各用途的模型和发送内容", "Models and data sent by feature") }}
    </summary>
    <p>
      {{
        t(
          "按已保存的选择显示。单次选择优先，请以发送前的预览为准。回环服务也可能转发请求。",
          "Saved selections are shown. A one-time choice takes precedence. Check the preview before sending. Loopback services may forward requests.",
        )
      }}
    </p>
    <dl>
      <dt data-default-route>{{ tr("默认 AI") }} · {{ base }}</dt>
      <dd>{{ t("未单独配置的用途使用。连接测试只验证所选服务，命令行登录需分别核对。","Used when no override is set. Tests apply to one service. Check CLI login separately.") }}</dd>
      <dt>{{ tr("本机分析") }} · {{ analysis }}</dt>
      <dd>{{ t("CPU 和空间地图可各自另选。整次盘点使用独立服务，不继承这里的选择。","CPU and space map can each override this. Whole-scan analysis uses its own service.") }}</dd>
      <dt>CPU · {{ route(cpu) }}</dt>
      <dd>
        {{
          t(
            "最近最多 30 条 CPU 读数的汇总。",
            "Summary of up to 30 recent CPU readings.",
          )
        }}
      </dd>
      <dt>{{ tr("空间地图") }} · {{ route(space) }}</dt>
      <dd>
        {{
          t(
            "所选对象的名称、技术目录名与索引统计，不含文件正文。",
            "Selected object names, technical folder names and index statistics. No file contents.",
          )
        }}
      </dd>
      <dt>
        {{ t("整次盘点", "Whole scan") }} ·
        {{ pending ? tr("正在读取…") : local.inventory }}
      </dt>
      <dd>
        {{
          t(
            "独立回环服务。仅汇总数字、问题和最近三轮问答，不附加文件正文。",
            "Separate loopback service. Totals, question and up to three recent exchanges. No file contents.",
          )
        }}
      </dd>
      <template v-if="hub">
        <dt>{{ tr("工单审核") }} · {{ review }}</dt>
        <dd>
          {{
            t(
              "本机免密 HTTP 可接收工单快照中的 Ticket。命令行需在 Hub 确认，仅允许标题、说明、范围、排除项和验收条件。",
              "Local anonymous HTTP may receive the Ticket object. CLI requires Hub consent and is limited to title, description, scope, exclusions and acceptance criteria.",
            )
          }}
        </dd>
      </template>
      <dt>
        {{ t("手动粘贴审核", "Pasted review") }} ·
        {{ pending ? tr("正在读取…") : local.review }}
      </dt>
      <dd>
        {{
          t(
            "独立回环服务。只发送标题、说明、范围和验收条件。",
            "Separate loopback service. Title, description, scope and acceptance criteria only.",
          )
        }}
      </dd>
      <dt>{{ t("开发执行", "Development execution") }}</dt>
      <dd>
        {{
          t(
            "按任务选择工具，使用该命令行的登录。任务指令和获准访问的工作树内容可能发送给工具服务商。",
            "Each task uses the selected CLI account. Instructions and authorized worktree content may reach that provider.",
          )
        }}
      </dd>
    </dl>
    <button class="outline" :disabled="pending" @click="retry++">
      {{ tr("重新读取") }}
    </button>
  </details>
</template>
<style scoped>
details {
  margin: 12px 0;
  padding: 14px 18px;
  border: 1px solid #8794ab55;
  border-radius: 10px;
  overflow-wrap: anywhere;
}
summary,
dt {
  font-weight: 600;
}
summary {
  cursor: pointer;
}
dd {
  margin: 4px 0 14px;
  line-height: 1.55;
}
</style>
