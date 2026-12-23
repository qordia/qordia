<script setup lang="ts">
import { computed } from 'vue';

import type { DemoControls } from '../../src/demo/demo';
import { LISTED, TOOLS } from '../../src/demo/desks';

const { controls } = defineProps<{ controls: DemoControls }>();
const { demo, ask } = controls;

/** The agent's entry in the manifest of the desk at the top of the page, in part. */
const entry = computed(
  () => `{
  "appId": "assistant",
  "interop": {
    "userChannels": {
      "listensFor": ["${demo.desk.context(demo.desk.first).type}"]
    }
  },
  "agent": {
    "tools": [${LISTED.map((tool) => `\n      "${tool}"`).join(',')}
    ]
  }
}`,
);
</script>

<template>
  <div class="agent">
    <div>
      <h3>Be the agent, and press a tool</h3>
      <button
        v-for="{ name, does } in TOOLS"
        :key="name"
        type="button"
        :aria-pressed="name === demo.answer?.tool"
        @click="ask(name)"
      >
        <code>{{ name }}</code> {{ does }}
      </button>
    </div>
    <div>
      <h3 v-if="demo.answer">Qordia {{ demo.answer.refused ? 'refused' : 'answered' }}</h3>
      <h3 v-else>What its desk lets it do</h3>
      <pre
        class="sheet"
        tabindex="0"
        role="status"
        :class="{ refused: demo.answer?.refused }"
      ><code>{{ demo.answer?.text ?? entry }}</code></pre>
    </div>
  </div>
</template>

<style scoped>
.agent {
  display: grid;
  gap: 28px 24px;
}

.agent > * {
  display: flex;
  flex-direction: column;
  gap: 10px;
  min-width: 0;
}

h3 {
  font-size: 21px;
  line-height: 1.3;
}

button {
  display: flex;
  flex-direction: column;
  gap: 5px;
  padding: 12px 16px;
  border: 1.5px solid var(--ink);
  border-radius: 4px;
  background: none;
  color: inherit;
  font: 16px/1.35 var(--sans);
  text-align: left;
  cursor: pointer;
}

button code {
  font-weight: 600;
}

button:hover {
  background: #fff;
}

[aria-pressed='true'],
[aria-pressed='true']:hover {
  background: var(--ink);
  color: #fff;
}

/* Tall enough for a message, so that an answer never moves the page. */
.sheet {
  box-sizing: border-box;
  height: 406px;
  overflow: auto;
  font-size: 14px;
}

.refused {
  white-space: pre-wrap;
}

@media (min-width: 640px) {
  .agent {
    grid-template-columns: minmax(0, 1fr) minmax(0, 2fr);
  }
}
</style>
