<script setup lang="ts">
import { useData } from 'vitepress';

import DocPage from './DocPage.vue';
import ForIt from './ForIt.vue';
import Home from './Home.vue';
import NotFound from './NotFound.vue';
import SiteFooter from './SiteFooter.vue';

const { frontmatter, page } = useData();
</script>

<template>
  <a class="skip" href="#content">Skip to the content</a>
  <NotFound v-if="page.isNotFound" />
  <Home v-else-if="frontmatter['layout'] === 'home'" />
  <ForIt v-else-if="frontmatter['layout'] === 'it'" />
  <DocPage v-else />
  <SiteFooter />
</template>
