<script setup lang="ts">
import { ref, computed, nextTick, onUnmounted } from "vue";
import { FolderOpen, Check, CircleCheck, ArrowRight } from "@lucide/vue";
import { DeckButton as Btn, DeckNotice, DeckEmpty } from "../design";
import { path, projects, type Page } from "./gallery";
defineProps<{ page: Page }>();
defineEmits<{ home: [] }>();
const step = ref(0),
  dir = ref(""),
  name = ref(""),
  error = ref("");
const folders = ["studio-web", "notes", "northwind"];
const available = computed(() =>
  folders.filter((d) => !projects.some((p) => p.dir === d)),
);
const wizard = ref<HTMLElement>();
function move(n: number) {
  step.value = n;
  error.value = "";
  nextTick(() => wizard.value?.focus());
}
function begin() {
  if (step.value !== 3 && dir.value) return;
  dir.value = "";
  name.value = "";
  move(0);
}
defineExpose({ begin });
function forward() {
  if (step.value === 0 && !dir.value) {
    error.value = "先选择一个项目目录。";
    return;
  }
  if (step.value === 1) {
    if (!name.value.trim()) {
      error.value = "请填写项目名称。";
      return;
    }
    if (
      projects.some(
        (p) => p.name.toLowerCase() === name.value.trim().toLowerCase(),
      )
    ) {
      error.value = "该名称已被使用，请换一个。";
      return;
    }
  }
  if (step.value === 2)
    projects.splice(1, 0, {
      name: name.value.trim(),
      dir: dir.value,
      task: "尚无任务",
      branch: "main",
      time: "刚刚",
      status: "待开始",
      color: "blue",
    });
  move(step.value + 1);
}
const saved = ref("11434"),
  draft = ref(saved.value),
  invalid = ref(false),
  message = ref(""),
  busy = ref(false);
const dirty = computed(() => draft.value !== saved.value);
function save() {
  invalid.value =
    !/^\d{1,5}$/.test(draft.value) ||
    Number(draft.value) < 1 ||
    Number(draft.value) > 65535;
  if (!invalid.value) {
    saved.value = String(Number(draft.value));
    draft.value = saved.value;
    message.value = "端口已保存，尚未验证连接。";
  }
}
let timer: number;
function test() {
  if (dirty.value || busy.value) return;
  busy.value = true;
  message.value = "";
  timer = window.setTimeout(() => {
    busy.value = false;
    message.value =
      saved.value === "11434"
        ? "示例连接成功，服务可用。"
        : "此端口没有示例服务。可改用 11434 后重试。";
  }, 800);
}
function clear() {
  invalid.value = false;
  message.value = "";
}
onUnmounted(() => clearTimeout(timer));
</script>
<template>
  <section class="paper pad stack" v-if="page === 'setup'">
    <template v-if="step < 3 && available.length">
      <ol class="steps">
        <li
          v-for="(label, i) in ['选择目录', '项目名称', '核对登记']"
          :key="label"
          :aria-current="i === step ? 'step' : undefined"
        >
          <span
            ><Check v-if="i < step" /><template v-else>{{
              i + 1
            }}</template></span
          >{{ label }}
        </li>
      </ol>
      <hr />
      <h2 tabindex="-1" ref="wizard">
        {{ ["选择本机项目目录", "设置项目名称", "核对项目信息"][step] }}
      </h2>
      <template v-if="step === 0"
        ><p class="muted">从示例目录中选择一个，不会读取电脑上的文件。</p>
        <div class="stack options">
          <label v-for="d in available" :key="d"
            ><input
              name="dir"
              type="radio"
              :checked="dir === d"
              @change="
                dir = d;
                name = d;
                error = '';
              "
            /><FolderOpen />{{ path(d) }}</label
          >
        </div>
      </template>
      <label v-else-if="step === 1" class="dk-field"
        >项目名称<input
          v-model="name"
          maxlength="64"
          @input="error = ''"
          :aria-invalid="!!error"
          :aria-describedby="error ? 'name-error' : undefined"
          @keydown.enter.prevent="forward"
      /></label>
      <template v-else
        ><p>{{ name.trim() }}</p>
        <code>{{ path(dir) }}</code
        ><DeckNotice
          >只添加到示例项目列表。不会修改目录内的文件。</DeckNotice
        ></template
      >
      <DeckNotice v-if="error" id="name-error" tone="error">{{
        error
      }}</DeckNotice>
      <div class="dk-actions">
        <Btn v-if="step" @click="move(step - 1)">上一步</Btn
        ><Btn kind="primary" @click="forward"
          >{{ step === 2 ? "确认登记" : "下一步" }}<ArrowRight
        /></Btn>
      </div>
    </template>
    <DeckEmpty
      v-else
      :title="step === 3 ? '已登记 ' + name.trim() : '没有剩余示例目录'"
      :detail="
        step === 3
          ? '在工作台的最近项目中可以找到它。'
          : '重置全部示例可以重新演练。'
      "
    >
      <template #icon><CircleCheck /></template>
      <Btn kind="primary" @click="$emit('home')">返回工作台</Btn
      ><Btn v-if="available.length" @click="begin">继续登记</Btn>
    </DeckEmpty>
  </section>
  <section class="paper pad stack" v-else-if="page === 'settings'">
    <div class="between">
      <h2>本机分析服务</h2>
      <span class="muted">{{ dirty ? "有未保存的更改" : "已保存" }}</span>
    </div>
    <p class="muted">
      只作用于本机分析。切换范例会保留草稿，刷新后恢复示例值。
    </p>
    <hr />
    <label class="dk-field"
      >服务端口<input
        inputmode="numeric"
        v-model="draft"
        :disabled="busy"
        @input="clear"
        :aria-invalid="invalid"
        :aria-describedby="invalid ? 'port-error' : 'port-help'"
    /></label>
    <p id="port-help" class="muted">
      当前已保存的地址为 <code>http://127.0.0.1:{{ saved }}</code>
    </p>
    <DeckNotice v-if="invalid" id="port-error" tone="error"
      >端口应为 1 到 65535 之间的整数。</DeckNotice
    >
    <DeckNotice
      v-if="message"
      :tone="message.startsWith('此') ? 'error' : 'success'"
      >{{ message }}</DeckNotice
    >
    <p v-if="dirty" class="muted">保存更改后才能测试新端口。</p>
    <div class="flow">
      <Btn kind="primary" :disabled="!dirty || busy" @click="save">保存配置</Btn
      ><Btn :busy="busy" :disabled="dirty" @click="test">{{
        busy ? "正在测试" : "测试已保存的连接"
      }}</Btn>
      <Btn
        v-if="dirty"
        kind="quiet"
        @click="
          draft = saved;
          clear();
        "
        >撤销更改</Btn
      >
    </div>
  </section>
</template>
