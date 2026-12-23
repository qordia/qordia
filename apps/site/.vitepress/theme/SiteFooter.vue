<script setup lang="ts">
import { REPOSITORY } from '../../src/links';
</script>

<template>
  <footer class="dark">
    <div class="wrap">
      <p>
        MIT or Apache 2.0, whichever your lawyers prefer. FDC3 belongs to FINOS, who have not
        reviewed or endorsed Qordia.
      </p>
      <nav aria-label="Footer">
        <a href="/docs/">Docs</a>
        <a href="/it#if-you-find-a-hole">Report a vulnerability</a>
        <a :href="REPOSITORY">GitHub</a>
        <a href="/llms.txt">llms.txt</a>
      </nav>
    </div>
  </footer>
</template>

<style scoped>
footer {
  background: var(--deep);
  font-size: 16px;
  line-height: 1.5;
}

.wrap {
  display: flex;
  flex-wrap: wrap;
  justify-content: space-between;
  gap: 12px 48px;
  padding-top: 26px;
  padding-bottom: 40px;
}

p {
  max-width: 62ch;
}

nav {
  display: flex;
  flex-wrap: wrap;
  gap: 0 24px;
}

a {
  display: flex;
  align-items: center;
  min-height: 44px;
}
</style>
