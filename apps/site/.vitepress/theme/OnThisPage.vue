<script setup lang="ts">
import { useData } from 'vitepress';

const { page } = useData();
</script>

<template>
  <nav v-if="page.headers.length > 0" aria-label="On this page">
    <slot />
    <ul>
      <li v-for="{ title, slug } in page.headers" :key="slug">
        <a :href="`#${slug}`">{{ title }}</a>
      </li>
    </ul>
  </nav>
</template>

<style scoped>
a {
  display: block;
  text-decoration-line: none;
}
</style>
