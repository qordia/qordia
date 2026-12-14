<script setup lang="ts">
import { useData } from 'vitepress';
import { computed } from 'vue';

import { REPOSITORY, address } from '../../src/links';

const LINKS = [
  { title: 'Docs', href: '/docs/' },
  { title: 'For IT', href: '/it' },
  { title: 'Status', href: '/#status' },
  { title: 'Contribute', href: '/#contribute' },
  { title: 'GitHub', href: REPOSITORY },
];

const { page } = useData();
const current = computed(() => {
  const here = address(page.value.relativePath);
  return here.startsWith('/docs/') ? '/docs/' : here;
});
</script>

<template>
  <header class="header wrap">
    <a class="name" href="/" aria-label="Qordia home">
      <svg width="30" height="30" viewBox="170 170 700 700" aria-hidden="true">
        <circle cx="480" cy="480" r="250" fill="none" stroke="currentColor" stroke-width="96" />
        <path d="M640 640L800 800" stroke="#fff" stroke-width="112" stroke-linecap="round" />
      </svg>
      Qordia
    </a>
    <slot />
    <nav aria-label="Main">
      <a
        v-for="{ title, href } in LINKS"
        :key="href"
        :href="href"
        :aria-current="href === current ? 'page' : undefined"
        >{{ title }}</a
      >
    </nav>
  </header>
</template>

<style scoped>
.header {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 2px 32px;
  padding-top: 14px;
  padding-bottom: 14px;
}

.name {
  display: flex;
  align-items: center;
  gap: 9px;
  min-height: 44px;
  font: 600 25px/1 var(--serif);
  letter-spacing: -0.02em;
  text-decoration: none;
}

nav {
  display: flex;
  flex-wrap: wrap;
  gap: 0 clamp(16px, 2vw, 28px);
  font-size: 17px;
  font-weight: 500;
}

nav a {
  display: flex;
  align-items: center;
  min-height: 44px;
}

nav a:not([aria-current]) {
  text-decoration-line: none;
}

/* All five in one row on the smallest phones. */
@media (max-width: 380px) {
  nav {
    gap: 0 12px;
    font-size: 16px;
  }
}
</style>
