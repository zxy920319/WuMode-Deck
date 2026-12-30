<script setup lang="ts">
import { tr, displayMessage, language } from "./messages";
import AskIcon from "./AskIcon.vue";
import DockerResource from "./DockerResource.vue";
import DockerScope from "./DockerScope.vue";

import { onMounted, ref } from "vue";
import { kinds,useDockerSession } from "./dockerSession";
defineEmits<{ analyze: [string, string] }>();
const props = defineProps<{
  auto?: boolean;
  source?: string;
  explain?: boolean;
  initialDays?: number;
  focusKind?: string;
}>();
onMounted(() => {
  if (props.auto && !session.view.value) void session.read().catch(()=>null);
});
const session=useDockerSession();
const {view,busy,info,page,stale,before,readAt,run,reset}=session;
const days=ref(props.initialDays || 30);
</script>
<template>
  <section>
    <h2>
      {{ focusKind === "cache" ? tr('Docker 构建缓存') : focusKind === "images" ? tr('Docker 镜像与引用') : tr('本机 Docker') }}
    </h2>
    <p>{{ tr(' 默认保护所有容器。关联的镜像和卷不能移除。只连接本机管道。移除不会进入隔离区。运行中的容器和被引用的卷不能移除。 ') }}</p>
    <p v-if="!busy && !view && !info">{{ language()==="en-US" ? "Current status not read. A snapshot lists images, containers and volumes without starting Docker." : "尚未读取当前状态。快照列出镜像、容器和卷的占用，不会启动 Docker。" }}</p>
    <button :class="view?'outline':'primary'" data-docker :disabled="busy" @click="run()">{{ view ? tr('重新读取') : language()==="en-US" ? "Read local status" : "读取本机状态" }}</button>
    <button v-if="view" class="outline" :disabled="busy" @click="reset">{{ tr('清空快照') }}</button>
    <small v-if="view" data-docker-time>{{ tr('上次读取 {0}',new Date(readAt).toLocaleTimeString()) }} · {{ stale ? tr('当前为历史数据，请重新读取后再操作。') : tr('各页面共享本次结果') }}</small>
    <p v-if="busy || info" role="status">
      {{ busy ? tr('等待本机确认或核对…') : displayMessage(info) }}
    </p>
    <template v-if="view">
      <div v-if="before.length" class="notice">
        <b>{{ tr('操作前后 · Docker 报告容量') }}</b>
        <p v-for="group in before" :key="group[0]">
          {{ group[0] }} · {{ group[2] }} →
          {{ view[1].totals.find((t) => t[0] === group[0])?.[2] ?? tr('未报告') }}
        </p>
        <small
          >{{ tr('同一引擎两次读数，包含同期其他操作，不能推算宿主磁盘释放量。') }}</small
        >
      </div>
      <p class="notice">{{ tr(' 已保护 {0} 个容器。Docker 的估算包含已停止的受保护容器，不能作为实际可释放空间。请以下方逐项核对结果为准。 ', view[1].rows.filter((r) => r.kind === "container" && r.protected)
            .length) }}</p>
      <table>
        <thead>
          <tr>
            <th>{{ tr('类型') }}</th>
            <th>{{ tr('数量') }}</th>
            <th>{{ tr('容量') }}</th>
            <th>{{ tr('引擎估算（未扣保护）') }}</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="(group, n) in view[1].totals" :key="group[0]">
            <td v-for="(value, i) in group" :key="i">
              {{ value
              }}<AskIcon
                v-if="explain && !i"
                :disabled="busy || stale"
                @click="
                  $emit(
                    'analyze',
                    ':docker-total:' + view[0] + ':' + n,
                    'Docker · ' + group[0],
                  )
                "
              />
            </td>
          </tr>
        </tbody>
      </table>
      <p v-if="source">{{ source }} · {{ tr('镜像、卷与容器不受缓存时间筛选影响。') }}</p>
      <label
        >{{ tr('构建缓存 ') }}<select
          v-model.number="days"
          :disabled="busy || stale"
          :aria-label="tr('构建缓存时间范围')"
        >
          <option v-for="d in [1, 3, 7, 30, 90, 180]" :value="d" :key="d">{{ tr(' 超过 {0} 天未用 ', d) }}</option>
        </select></label
      >
      <DockerScope :report="view" :days="days" :source="source || tr('本机 Docker')" :page="explain?'files':focusKind || initialDays?'cleanup':'docker'" :stale="stale"/>
      <DockerResource :report="view" :key="view[0]" :source="source || tr('本机 Docker')" :days="days" :stale="stale" />
      <button
        data-prune
        :disabled="busy || stale"
        class="outline"
        @click="run({ kind: 'prune_cache', ...(days === 30 ? {} : { days }) })"
      >{{ tr(' 清理超过 {0} 天未用的构建缓存 ', days) }}</button>
      <p>{{ tr('{0} 项 · 快照保留 2 分钟', view[1].rows.length) }}</p>
      <table>
        <thead>
          <tr>
            <th>{{ tr('类型') }}</th>
            <th>{{ tr('名称') }}</th>
            <th>{{ tr('容量') }}</th>
            <th>{{ tr('状态或驱动') }}</th>
            <th>{{ tr('操作') }}</th>
          </tr>
        </thead>
        <tbody>
          <tr
            v-for="(row, i) in view[1].rows.slice(page * 30, page * 30 + 30)"
            :key="[view[0], row.kind, row.id, i].join(':')"
          >
            <td>{{ displayMessage(kinds[row.kind]) }}</td>
            <td>
              <AskIcon
                v-if="explain"
                :disabled="busy || stale"
                @click="
                  $emit(
                    'analyze',
                    ':docker:' + view[0] + ':' + (page * 30 + i),
                    kinds[row.kind] + ' · ' + row.name,
                  )
                "
              />{{ row.name }}<br />{{ row.id.slice(0, 20) }}
              <DockerResource :report="view" :index="page * 30 + i" :source="source || tr('本机 Docker')" :days="days" :stale="stale" />
            </td>
            <td>{{ row.size }}</td>
            <td>{{ displayMessage(row.state) }}</td>
            <td>
              <button
                class="outline"
                data-remove
                :disabled="busy || stale || !row.eligible || row.protected || view[1].rows.some(r => r !== row && r.kind === row.kind && r.id === row.id)"
                @click="run({ kind: 'remove', index: page * 30 + i })"
              >
                {{ row.eligible && !row.protected ? tr('移除') : tr('受保护') }}
              </button>
              <button
                data-protect
                :disabled="busy || stale"
                @click="
                  run({
                    kind: 'protect',
                    index: page * 30 + i,
                    locked: !row.protected,
                  })
                "
              >
                {{ row.protected ? tr('解除保护') : tr('保护') }}
              </button>
            </td>
          </tr>
        </tbody>
      </table>
      <footer v-if="view[1].rows.length > 30">
        <button :disabled="busy || !page" @click="page--">{{ tr('上一页') }}</button>{{ tr('第 ') }}{{ page + 1 }}{{ tr(' 页') }}<button
          :disabled="busy || (page + 1) * 30 >= view[1].rows.length"
          @click="page++"
        >{{ tr(' 下一页 ') }}</button>
      </footer>
    </template>
  </section>
</template>
<style scoped>
section {
  margin-block: 1rem;
  padding: 20px 24px;
  overflow-x: auto;
}
td,
th {
  text-align: left;
  overflow-wrap: anywhere;
  white-space: normal;
}
section > label {
  display: flex;
  align-items: center;
  gap: 12px;
  margin: 18px 0 12px;
}
section > button {
  margin: 4px 8px 8px 0;
}
</style>
