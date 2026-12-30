<script setup lang="ts">
import { language } from "./messages";
defineProps<{ mft?: boolean }>();
</script>
<template>
  <small data-scan-scope>
    {{ language() === "en-US"
      ? (mft ? "MFT" : "Standard scan") + " · Selected paths only. Excludes network drives and Deck data."
      : (mft ? "MFT 盘点" : "普通盘点") + " · 仅限所选范围，排除网络盘和 Deck 数据。" }}
  </small>
</template>
