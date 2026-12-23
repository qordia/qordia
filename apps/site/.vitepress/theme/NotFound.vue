<script setup lang="ts">
import SiteHeader from './SiteHeader.vue';
</script>

<template>
  <div class="dark">
    <SiteHeader />
    <main id="content" class="wrap stack">
      <h1>There is no page here.</h1>
      <p>
        It may have moved. <a href="/docs/">The docs</a> list every page we have, and you can search
        them.
      </p>
    </main>
  </div>
</template>

<style scoped>
main {
  padding-top: 40px;
  padding-bottom: 96px;
}
</style>
