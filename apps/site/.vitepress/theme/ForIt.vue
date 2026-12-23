<script setup lang="ts">
import { useData } from 'vitepress';

import OnThisPage from './OnThisPage.vue';
import SiteHeader from './SiteHeader.vue';

const { frontmatter } = useData();
</script>

<template>
  <div class="dark">
    <SiteHeader />
    <div class="top wrap columns">
      <h1>{{ frontmatter['heading'] }}</h1>
      <div class="stack">
        <p>{{ frontmatter['lead'] }}</p>
        <p class="small">{{ frontmatter['note'] }}</p>
      </div>
    </div>
  </div>
  <div class="it wrap columns">
    <OnThisPage class="here" />
    <main id="content"><Content class="prose" /></main>
  </div>
</template>

<style scoped>
.top {
  align-items: flex-end;
  gap: 24px 64px;
  padding-top: clamp(22px, 3vw, 44px);
  padding-bottom: clamp(36px, 4vw, 60px);
}

h1 {
  flex: 2 1 520px;
}

.top div {
  flex: 1 1 340px;
  gap: 12px;
}

.it {
  gap: 0 72px;
}

.here {
  flex: 1 1 220px;
  max-width: 250px;
  padding: 56px 0 16px;
  font-size: 17px;
  line-height: 1.4;
}

.here :deep(a) {
  display: flex;
  align-items: center;
  min-height: 44px;
}

main {
  flex: 999 1 560px;
  padding: 60px 0 96px;
}

.prose :deep(h2) {
  margin-top: 68px;
  font-size: clamp(26px, 2.6vw, 36px);
  line-height: 1.12;
  letter-spacing: -0.02em;
}

.prose :deep(h2:first-child) {
  margin-top: 0;
}

.prose :deep(:is(p, ul)) {
  max-width: 66ch;
}
</style>
