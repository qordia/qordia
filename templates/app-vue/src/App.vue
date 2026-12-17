<script setup>
import { ref } from 'vue';

import { TICKERS, linkInstruments } from './instrument.js';

const title = document.title;
const share = ref();
const shown = ref('');
linkInstruments((ticker) => (shown.value = ticker)).then((link) => (share.value = link));
</script>

<template>
  <main>
    <h1>{{ title }}</h1>
    <button
      v-for="ticker in TICKERS"
      :key="ticker"
      :data-ticker="ticker"
      :disabled="!share"
      @click="share(ticker)"
    >
      {{ ticker }}
    </button>
    <p>
      Picked in another app: <output>{{ shown }}</output>
    </p>
  </main>
</template>
