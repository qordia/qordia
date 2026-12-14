<script setup lang="ts">
import { useData } from 'vitepress';
import { computed } from 'vue';

import { REPOSITORY, address } from '../../src/links';
import { SIDEBAR } from '../../src/nav';
import DocsSearch from './DocsSearch.vue';
import OnThisPage from './OnThisPage.vue';
import SideNav from './SideNav.vue';
import SiteHeader from './SiteHeader.vue';

// The pages in the sidebar's order. Its links into a page, and to the reference, are not pages.
const PAGES = SIDEBAR.flatMap(({ pages }) => pages).filter(({ href }) =>
  /^\/docs\/[^#]*$/.test(href),
);

const { page } = useData();
const next = computed(() => {
  const at = PAGES.findIndex(({ href }) => href === address(page.value.relativePath));
  return at === -1 ? undefined : PAGES[at + 1];
});
</script>

<template>
  <div class="sky">
    <SiteHeader><DocsSearch /></SiteHeader>
  </div>
  <div class="docs wrap">
    <details class="narrow" :key="page.relativePath">
      <summary>All the docs</summary>
      <SideNav />
    </details>
    <SideNav class="side" />
    <main id="content">
      <Content class="prose" />
      <div class="after">
        <a :href="`${REPOSITORY}/edit/main/docs/${page.filePath}`">Correct this page on GitHub</a>
        <a v-if="next" :href="next.href">Next: {{ next.title }}</a>
      </div>
    </main>
    <OnThisPage class="here"><p>On this page</p></OnThisPage>
  </div>
</template>

<style scoped>
.docs {
  display: grid;
  grid-template-columns: 242px minmax(0, 750px);
  gap: 0 56px;
}

.side {
  padding: 38px 0 56px;
}

.narrow,
.here {
  display: none;
}

main {
  min-width: 0;
  padding: 44px 0 80px;
}

.after {
  display: flex;
  flex-wrap: wrap;
  justify-content: space-between;
  gap: 4px 32px;
  margin-top: 46px;
  padding-top: 18px;
  border-top: 2px solid var(--ink);
}

.after a {
  display: flex;
  align-items: center;
  min-height: 44px;
}

.here p {
  margin-bottom: 4px;
  font: 600 17px/1.4 var(--serif);
}

.here :deep(a) {
  padding: 7px 0;
}

@media (min-width: 1240px) {
  .docs {
    grid-template-columns: 242px minmax(0, 750px) minmax(0, 192px);
  }

  .here {
    display: block;
    position: sticky;
    top: 0;
    max-height: 100vh;
    box-sizing: border-box;
    padding: 50px 0 40px;
    overflow-y: auto;
    font-size: 16px;
    line-height: 1.4;
  }
}

@media (max-width: 859px) {
  .docs {
    display: block;
  }

  .side {
    display: none;
  }

  .narrow {
    display: block;
    padding: 14px 0;
    border-bottom: 1px solid var(--line);
  }

  summary {
    min-height: 44px;
    font-weight: 600;
    line-height: 44px;
    cursor: pointer;
  }

  main {
    padding-top: 30px;
  }
}
</style>
