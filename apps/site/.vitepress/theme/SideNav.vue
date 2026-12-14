<script setup lang="ts">
import { useData } from 'vitepress';
import { computed } from 'vue';

import { address } from '../../src/links';
import { SIDEBAR } from '../../src/nav';

const { page } = useData();
const here = computed(() => address(page.value.relativePath));
</script>

<template>
  <nav aria-label="Docs">
    <div v-for="{ title, pages } in SIDEBAR" :key="title">
      <p>{{ title }}</p>
      <ul>
        <li v-for="item in pages" :key="item.href">
          <a :href="item.href" :aria-current="item.href === here ? 'page' : undefined">{{
            item.title
          }}</a>
        </li>
      </ul>
    </div>
  </nav>
</template>

<style scoped>
nav {
  display: flex;
  flex-direction: column;
  gap: 22px;
  font-size: 16px;
  line-height: 1.4;
}

p {
  margin-bottom: 2px;
  font: 600 17px/1.4 var(--serif);
}

a {
  display: flex;
  align-items: center;
  min-height: 34px;
}

a:not([aria-current]) {
  text-decoration-line: none;
}

a[aria-current] {
  font-weight: 700;
}
</style>
