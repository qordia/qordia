<script setup lang="ts">
defineProps<{ caption: string; code?: string }>();
</script>

<template>
  <figure>
    <figcaption>{{ caption }}</figcaption>
    <slot>
      <pre class="sheet" tabindex="0"><code>{{ code }}</code></pre>
    </slot>
  </figure>
</template>

<style scoped>
figure {
  display: flex;
  flex-direction: column;
  gap: 10px;
}

figcaption {
  font-weight: 600;
  line-height: 1.35;
}
</style>
