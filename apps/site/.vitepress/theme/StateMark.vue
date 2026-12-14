<script setup lang="ts">
defineProps<{ done: 'all' | 'half' | 'none' }>();
</script>

<template>
  <span class="state">
    <svg width="15" height="15" viewBox="0 0 15 15" aria-hidden="true">
      <circle
        cx="7.5"
        cy="7.5"
        r="6.5"
        :fill="done === 'all' ? 'currentColor' : 'none'"
        stroke="currentColor"
        stroke-width="2"
      />
      <path v-if="done === 'half'" d="M7.5 1a6.5 6.5 0 0 0 0 13z" fill="currentColor" />
    </svg>
    <slot />
  </span>
</template>

<style scoped>
.state {
  display: inline-flex;
  align-items: center;
  gap: 10px;
  white-space: nowrap;
}
</style>
