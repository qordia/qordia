<script setup lang="ts">
defineProps<{ channel: number; on: boolean }>();
</script>

<template>
  <!-- A channel as Qordia's dock shows it: a ring in its colour round its number. -->
  <span class="ring" :class="{ on }" :data-channel="channel">{{ channel }}</span>
</template>

<style scoped>
.ring {
  display: inline-grid;
  box-sizing: border-box;
  flex: none;
  place-items: center;
  width: 26px;
  height: 26px;
  border: 1.5px solid currentcolor;
  border-radius: 50%;
  font: 600 13px/1 var(--sans);
}

.on {
  border: 5px solid var(--channel);
  font-size: 12px;
  font-weight: 700;
}
</style>
