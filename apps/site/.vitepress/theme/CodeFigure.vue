<script setup lang="ts">
defineProps<{ number: number; caption: string; code?: string }>();
</script>

<template>
  <figure class="stack">
    <slot>
      <pre class="sheet" tabindex="0"><code>{{ code }}</code></pre>
    </slot>
    <figcaption>
      <strong>Fig. {{ number }}</strong> {{ caption }}
    </figcaption>
  </figure>
</template>

<style scoped>
figure {
  gap: 10px;
}

figcaption {
  color: var(--muted);
  font-size: 16px;
  line-height: 1.45;
}

strong {
  color: var(--ink);
}
</style>
