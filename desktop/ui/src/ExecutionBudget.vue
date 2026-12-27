<script setup lang="ts">
import { computed, ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { language } from "./messages";

type Price = { model: string; input: number; cached: number; output: number };
type Policy = {
  tokens: number;
  cents: number;
  pause: boolean;
  price: Price | null;
};
type Entry = {
  scope: string;
  level: "project" | "ticket" | "run";
  label: string;
  version: number;
  policy: Policy;
  remote: number;
  tokens: number | null;
  usd: number | null;
  runs: number;
  metered: number;
  attempts: number;
  known: number;
  priced: number;
  since: number | null;
  until: number | null;
  models: string[];
  unknownModel: boolean;
  status: "normal" | "reached" | "near" | "incomplete";
  pause: boolean;
};
const t = (cn: string, en: string) => (language() === "en-US" ? en : cn);
const items = ref<Entry[]>([]),
  scope = ref(""),
  busy = ref(false),
  message = ref(""),
  loaded = ref(false);
const selected = computed(() =>
  items.value.find((item) => item.scope === scope.value),
);
const tokens = ref(""),
  amount = ref(""),
  pause = ref(false),
  model = ref(""),
  rates = ref(["", "", ""]);
const unit = 1_000_000;
const fmt = (n: number | null) =>
  n == null ? t("未知", "Unknown") : n.toLocaleString(language());
const stamp = (time: number | null) =>
  time ? new Date(time * 1000).toLocaleString(language()) : "—";
const status = (item: Entry) =>
  ({
    normal: "",
    reached: t("已达上限", "Limit reached"),
    near: t("已用至少 80%", "At least 80% used"),
    incomplete: t("计量或价格不完整", "Missing counts or pricing"),
  })[item.status];
const label = (item: Entry) =>
  ({
    project: t("项目", "Project"),
    ticket: t("工单", "Ticket"),
    run: t("执行", "Run"),
  })[item.level] +
  " · " +
  item.label.replace(/^https:\/\/github.com\//, "").replace(/\.git$/, "");
function select(key: string) {
  scope.value = key;
  const p = selected.value?.policy;
  tokens.value = p?.tokens ? String(p.tokens) : "";
  amount.value = p?.cents ? String(p.cents / 100) : "";
  pause.value = !!p?.pause;
  model.value = p?.price?.model ?? "";
  const price = p?.price;
  rates.value = price
    ? [price.input, price.cached, price.output].map((n) => String(n / unit))
    : ["", "", ""];
  message.value = "";
}
async function load(policy?: Policy) {
  if (busy.value) return;
  const old = selected.value;
  busy.value = true;
  message.value = "";
  try {
    const request =
      policy && old
        ? {
            action: "save_budget",
            scope: old.scope,
            version: old.version,
            policy,
          }
        : { action: "budgets" };
    const result = await invoke<{ items: Entry[] }>("token_meter", { request });
    items.value = result.items;
    loaded.value = true;
    select(
      items.value.find((item) => item.scope === old?.scope)?.scope ??
        items.value.find((item) => !!status(item))?.scope ??
        items.value[0]?.scope ??
        "",
    );
    if (policy)
      message.value = t(
        "预算已保存。已暂停的任务需在 Hub 原票手动继续。",
        "Budget saved. Resume paused work explicitly on its Hub ticket.",
      );
  } catch {
    message.value = t(
      "请核对本机开发授权、预算范围和单价，再刷新重试。",
      "Check local authorization, scope and prices, then refresh.",
    );
  } finally {
    busy.value = false;
  }
}
function save() {
  if (!selected.value) return;
  const hasRate = !!model.value || rates.value.some(Boolean);
  const [input, cached, output] = rates.value.map((n) =>
    Math.round(Number(n) * unit),
  );
  if (
    (tokens.value && !/^\d{1,13}$/.test(tokens.value)) ||
    Number(tokens.value) > 1e12 ||
    (amount.value && !/^\d{1,11}(\.\d{1,2})?$/.test(amount.value)) ||
    Number(amount.value) > 1e10 ||
    (hasRate &&
      (!/^[a-zA-Z0-9._:/-]{1,80}$/.test(model.value) ||
        rates.value.some(
          (v) => !/^\d{1,7}(\.\d{1,6})?$/.test(v) || Number(v) > unit,
        ) ||
        !(input || output)))
  ) {
    message.value = t(
      "请核对上限和模型单价。填写模型时需要三项单价。",
      "Check limits and all three prices for the selected model.",
    );
    return;
  }
  void load({
    tokens: Number(tokens.value),
    cents: Math.round(Number(amount.value) * 100),
    pause: pause.value,
    price: hasRate ? { model: model.value, input, cached, output } : null,
  });
}
</script>
<template>
  <details
    class="execution-budget"
    @toggle="($event.target as HTMLDetailsElement).open && !loaded && load()"
  >
    <summary>{{ t("远程开发预算", "Remote development budgets") }}</summary>
    <div class="tm-line">
      <select
        v-if="items.length"
        :aria-label="t('预算范围', 'Budget scope')"
        :disabled="busy"
        :value="scope"
        @change="select(($event.target as HTMLSelectElement).value)"
      >
        <option v-for="item in items" :key="item.scope" :value="item.scope">
          {{ label(item) }} {{ status(item) }}
        </option>
      </select>
      <button type="button" :disabled="busy" @click="load()">
        {{
          busy ? t("核对中…", "Checking…") : t("刷新预算", "Refresh budgets")
        }}
      </button>
    </div>
    <p v-if="loaded && !items.length">
      {{
        t(
          "在此电脑绑定开发项目后设置预算。",
          "Bind a development project on this computer to set a budget.",
        )
      }}
    </p>
    <template v-if="selected">
      <p>
        <strong
          >{{ fmt(selected.tokens) }} Token ·
          {{
            selected.usd === null
              ? t("费用未知", "Cost unknown")
              : "$" +
                selected.usd.toLocaleString(language(), {
                  maximumFractionDigits: 8,
                })
          }}</strong
        >
        <span v-if="status(selected)" class="tm-warning">
          · {{ status(selected) }}
          {{
            selected.pause ? t("· 暂停下一轮", "· Pauses next turn") : ""
          }}</span
        >
      </p>
      <p>
        {{ t("已计量执行", "Runs metered") }} {{ selected.metered }} /
        {{ selected.runs }} · {{ t("已计量调用", "Calls metered") }}
        {{ selected.known }} / {{ selected.attempts }} ·
        {{ t("已计价调用", "Priced calls") }} {{ selected.priced }} /
        {{ selected.attempts }}
      </p>
      <p>
        {{ stamp(selected.since) }} – {{ stamp(selected.until) }} ·
        {{
          [
            ...selected.models,
            ...(selected.unknownModel ? [t("模型未知", "Unknown model")] : []),
          ].join(", ") || "—"
        }}
      </p>
      <p v-if="selected.remote">
        {{ t("Hub 本次派发上限", "Hub dispatch limit") }} ·
        {{ fmt(selected.remote) }} Token
      </p>
      <small>{{
        t(
          "仅累加本机受托 Codex 评审和开发的原生计量，含缓存输入。缺失部分不补零，不外推费用。服务商额度和限流请在 AI 与模型中单独核对。",
          "Local Codex review and development only, including cached input. Missing calls are excluded. Check provider quotas separately in AI and models.",
        )
      }}</small>
      <form @submit.prevent="save">
        <fieldset :disabled="busy">
          <label
            >{{ t("Token 上限", "Token limit") }}
            <input
              v-model.trim="tokens"
              inputmode="numeric"
              :placeholder="t('不限', 'No limit')"
          /></label>
          <label
            >{{ t("费用上限（美元）", "Cost limit (USD)") }}
            <input
              v-model.trim="amount"
              inputmode="decimal"
              :placeholder="t('不限', 'No limit')"
          /></label>
          <label
            >{{ t("预算策略", "Action") }}
            <select v-model="pause">
              <option :value="false">{{ t("只提醒", "Notify only") }}</option>
              <option :value="true">
                {{ t("暂停下一轮", "Pause next turn") }}
              </option>
            </select></label
          >
        </fieldset>
        <details>
          <summary>
            {{
              t(
                "本机合同单价 · 美元 / 百万 Token",
                "Local contract prices · USD per million tokens",
              )
            }}
          </summary>
          <small>{{
            t(
              "仅在模型完全匹配且缓存用量明确时按填写的费率估算所选范围。无可靠单价时留空。",
              "Applied to this scope only for an exact model match with known cache usage. Leave blank without verified prices.",
            )
          }}</small>
          <fieldset :disabled="busy">
            <label
              >{{ t("模型 ID", "Model ID") }}
              <input v-model.trim="model" maxlength="80"
            /></label>
            <label
              v-for="(name, i) in [
                t('非缓存输入', 'Uncached input'),
                t('缓存输入', 'Cached input'),
                t('输出', 'Output'),
              ]"
              :key="i"
              >{{ name }} <input v-model.trim="rates[i]" inputmode="decimal"
            /></label>
          </fieldset>
        </details>
        <small>{{
          t(
            "本机累计，80% 时提醒。选择暂停后，达到上限或缺少所需计量时不再启动下一轮。单轮可能超限。清空上限可关闭本机限制，Hub 限制仍有效。",
            "Cumulative on this device. Alerts start at 80%. Pause blocks the next call at the limit or if required data is missing. One call may exceed the cap. Clearing local limits preserves any Hub limit.",
          )
        }}</small>
        <button type="submit" :disabled="busy">
          {{ t("保存预算", "Save budget") }}
        </button>
      </form>
    </template>
    <p v-if="message" role="status">{{ message }}</p>
  </details>
</template>
<style scoped>
.execution-budget {
  border-block: 1px solid #80808035;
  padding: 12px 0;
  margin-bottom: 12px;
}
.execution-budget summary {
  cursor: pointer;
  font-weight: 600;
}
.execution-budget small {
  display: block;
  margin: 8px 0;
  line-height: 1.55;
}
fieldset {
  display: flex;
  flex-wrap: wrap;
  gap: 12px;
  border: 0;
  padding: 10px 0;
}
fieldset label {
  display: grid;
  gap: 4px;
  max-width: 100%;
}
fieldset input {
  min-width: 0;
  width: 10rem;
  max-width: 100%;
}
select {
  max-width: 100%;
}
.tm-line {
  margin-top: 10px;
}
</style>
