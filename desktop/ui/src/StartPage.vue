<script setup lang="ts">
import {ref} from "vue";
import { locale, ui } from "./i18n";
import { initialPage, startKey } from "./startPage";
const start = ref(initialPage());
const error = ref(false);
function save() {
  try {
    localStorage.setItem(startKey, start.value);
    error.value = false;
  } catch {
    error.value = true;
  }
}
</script>
<template>
  <label class="wu-row">
    {{ locale === "en-US" ? "Start page" : "启动页" }}
    <select v-model="start" @change="save">
      <option value="home">{{ locale === "en-US" ? "Home" : "工作台" }}</option>
      <option value="files">{{ ui.files }}</option>
      <option value="tasks">{{ ui.tasks }}</option>
      <option value="monitor">{{ ui.monitor }}</option>
      <option value="cleanup">{{ ui.cleanup }}</option>
    </select>
    <span v-if="error" role="alert">{{ locale === "en-US" ? "Could not save" : "启动页未保存" }}</span>
  </label>
</template>
