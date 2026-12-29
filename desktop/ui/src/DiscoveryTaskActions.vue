<script setup lang="ts">
import { Pause, Play, Plus, ChevronRight, Check } from "@lucide/vue";
import { DeckButton as Btn } from "./design";
import { useDiscovery, t, type Task } from "./discoveryState";
defineProps<{ task: Task; detail?: boolean }>();
const { state: s, progress, showTask, newTask, projectFor } = useDiscovery();
</script>
<template>
  <div class="flow actions">
    <Btn
      v-if="task.phase === 'completed'"
      class="priority"
      kind="primary"
      @click="newTask(projectFor(task)?.root)"
      ><Plus />{{ t("新建任务", "New task") }}</Btn
    >
    <Btn
      v-else-if="task.phase !== 'interrupted'"
      class="priority"
      kind="primary"
      :busy="s.busy === task.branch"
      :disabled="!!s.busy"
      @click="progress(task)"
    >
      <Pause v-if="task.phase === 'running'" /><Play v-else />
      {{
        task.phase === "running"
          ? t("暂停任务", "Pause task")
          : task.phase === "paused"
            ? t("继续任务", "Resume task")
            : t("开始任务", "Start task")
      }}
    </Btn>
    <Btn v-if="!detail" kind="quiet" @click="showTask(task)"
      >{{
        task.phase === "completed"
          ? t("查看结果", "View results")
          : t("任务详情", "Task details")
      }}<ChevronRight
    /></Btn>
    <Btn
      v-if="detail && !task.codex && task.phase === 'running'"
      :disabled="!!s.busy"
      @click="progress(task, 'completed')"
      ><Check />{{ t("标记完成", "Mark complete") }}</Btn
    >
    <Btn
      v-if="detail && task.codex && task.phase !== 'completed'"
      :disabled="!!s.busy"
      @click="progress(task, 'pending')"
      >{{ t("改为手动编辑", "Switch to manual") }}</Btn
    >
  </div>
</template>
