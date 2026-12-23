<script setup lang="ts">
import { computed } from 'vue';

import type { DemoControls } from '../../src/demo/demo';
import { hearing, saying } from '../../src/figures';

const { controls } = defineProps<{ controls: DemoControls }>();
const { demo, pick } = controls;

/** The parts of a message, before there is one to show. */
const SHAPE = `{
  "context": {
    "id": {
      …
    },
    "name": …,
    "type": …
  },
  "metadata": {
    "source": {
      "appId": …,
      "instanceId": …
    },
    "timestamp": …,
    "traceId": …
  }
}`;

const said = computed(() => demo.desk.context(demo.picked));
</script>

<template>
  <div class="click">
    <div class="picks" role="group" :aria-label="`Pick a ${demo.desk.row}`">
      <span>Pick a {{ demo.desk.row }} here too:</span>
      <button
        v-for="{ id } in demo.desk.rows"
        :key="id"
        type="button"
        :aria-pressed="id === demo.picked"
        @click="pick(id)"
      >
        {{ id }}
      </button>
    </div>
    <div class="parts">
      <section>
        <h3>{{ demo.desk.titles.one }} says it</h3>
        <p>One call, with whatever was clicked.</p>
        <pre class="sheet" tabindex="0"><code>{{ saying(said) }}</code></pre>
      </section>
      <section>
        <h3>Qordia passes it on</h3>
        <p>
          To every window on that channel, with who said it and when. This page prints the last one
          it got.
        </p>
        <pre class="sheet" tabindex="0"><code v-if="demo.heard">{{
          JSON.stringify(demo.heard, null, 2)
        }}</code><code v-else class="quiet">{{ SHAPE }}</code></pre>
      </section>
      <section>
        <h3>{{ demo.desk.titles.two }} listens for it</h3>
        <p>
          One listener, in any framework. <code>@qordia/react</code> has a hook that does the same.
        </p>
        <pre class="sheet" tabindex="0"><code>{{ hearing(said.type) }}</code></pre>
      </section>
    </div>
  </div>
</template>

<style scoped>
.picks {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
  margin-bottom: 28px;
}

.picks span {
  margin-right: 6px;
  color: var(--muted);
}

button {
  min-height: 44px;
  padding: 0 16px;
  border: 1.5px solid var(--ink);
  border-radius: 4px;
  background: none;
  color: inherit;
  font: 500 16px var(--sans);
  cursor: pointer;
}

button:hover {
  background: var(--panel);
}

[aria-pressed='true'],
[aria-pressed='true']:hover {
  background: var(--ink);
  color: #fff;
}

.parts {
  display: grid;
  gap: 32px 24px;
}

section {
  display: flex;
  flex-direction: column;
  min-width: 0;
}

h3 {
  font-size: 23px;
  line-height: 1.25;
  letter-spacing: -0.01em;
}

p {
  margin: 4px 0 14px;
  font-size: 17px;
  line-height: 1.5;
}

.quiet {
  color: var(--muted);
}

@media (min-width: 1080px) {
  .parts {
    grid-template-columns: minmax(0, 7fr) minmax(0, 11fr) minmax(0, 7fr);
    grid-template-rows: auto auto 1fr;
  }

  section {
    display: grid;
    grid-row: span 3;
    grid-template-rows: subgrid;
    gap: 0;
  }

  .sheet {
    align-self: start;
    font-size: 14px;
  }
}
</style>
