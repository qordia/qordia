<script setup lang="ts">
import { computed } from 'vue';

import type { DemoControls } from '../../src/demo/demo';
import { DESKS, WINDOWS } from '../../src/demo/desks';
import ChannelRing from './ChannelRing.vue';

const { controls } = defineProps<{ controls: DemoControls }>();
const { demo, open, pick, join } = controls;

const CHANNELS = [1, 2, 3];
const ROWS = DESKS.flatMap(({ rows, chart }) => rows.map((row) => ({ ...row, chart })));

/** The points of the chart of `past`, in a box of 300 by 78. */
function line(past: number[]): string {
  const low = Math.min(...past);
  const height = Math.max(...past) - low;
  const step = 300 / (past.length - 1);
  return past
    .map((value, at) => `${String(at * step)},${String(74 - ((value - low) / height) * 70)}`)
    .join(' ');
}

/** A cord from each window to the next one on the same channel. */
const cords = computed(() => {
  const at = WINDOWS.map((window) => demo.on[window]);
  return [
    { from: 0, to: 1, joined: at[0] === at[1] },
    { from: 1, to: 2, joined: at[1] === at[2] },
    { from: 0, to: 2, joined: at[0] === at[2] && at[1] !== at[0] },
  ]
    .filter(({ joined }) => joined)
    .map(({ from, to }) => ({ from, span: to - from, channel: at[from] ?? 1 }));
});
</script>

<template>
  <section class="desk" aria-label="A desk to try">
    <div class="choice">
      <span class="soft">Try it as</span>
      <button
        v-for="desk in DESKS"
        :key="desk.name"
        type="button"
        :aria-pressed="desk.name === demo.desk.name"
        @click="open(desk)"
      >
        {{ desk.name }}
      </button>
    </div>

    <div class="windows">
      <div v-for="window in WINDOWS" :key="window" class="window">
        <div class="title">
          {{ demo.desk.titles[window] }}
          <svg width="74" height="10" viewBox="0 0 74 10" aria-hidden="true">
            <path d="M0 5.5h10M32.5 .5h9v9h-9zM64 .5l9 9M73 .5l-9 9" />
          </svg>
        </div>
        <div v-if="window === 'one'" class="scroll">
          <table>
            <thead>
              <tr>
                <th v-for="column in demo.desk.columns" :key="column" scope="col">{{ column }}</th>
              </tr>
            </thead>
            <tbody>
              <tr v-for="{ id, cells } in demo.desk.rows" :key="id">
                <td>
                  <button type="button" :aria-pressed="id === demo.picked" @click="pick(id)">
                    {{ id }}
                  </button>
                </td>
                <td v-for="cell in cells" :key="cell">{{ cell }}</td>
              </tr>
            </tbody>
          </table>
        </div>
        <!-- Each has the view of every row of both desks, so that a click never changes its height. -->
        <div v-else-if="window === 'two'" class="views">
          <div
            v-for="{ id, past, note, chart } in ROWS"
            :key="id"
            class="view chart"
            :class="{ away: id !== demo.shown.two }"
          >
            <p class="name">{{ id }}</p>
            <svg
              viewBox="0 0 300 78"
              preserveAspectRatio="none"
              role="img"
              :aria-label="`${id}, ${chart}`"
            >
              <polyline :points="line(past)" />
            </svg>
            <p class="note">{{ note }}</p>
          </div>
        </div>
        <div v-else class="views">
          <div
            v-for="{ id, lines } in ROWS"
            :key="id"
            class="view"
            :class="{ away: id !== demo.shown.three }"
          >
            <p class="name">{{ id }}</p>
            <ul :class="{ tight: lines.length > 4 }">
              <li v-for="{ left, right, tone } in lines" :key="left" :class="tone">
                <span>{{ left }}</span> <span>{{ right }}</span>
              </li>
            </ul>
          </div>
        </div>
      </div>
    </div>

    <p class="status" role="status">{{ demo.said }}</p>

    <div class="dock">
      <div class="here">
        <span class="owner">This page</span>
        <ChannelRing :channel="1" on />
      </div>
      <div class="channels">
        <div
          v-for="window in WINDOWS"
          :key="window"
          class="entry"
          role="group"
          :aria-label="`${demo.desk.titles[window]}, channel`"
        >
          <span class="owner" aria-hidden="true">{{ demo.desk.titles[window] }}</span>
          <button
            v-for="channel in CHANNELS"
            :key="channel"
            type="button"
            :aria-label="`Channel ${String(channel)}`"
            :aria-pressed="demo.on[window] === channel"
            @click="join(window, channel)"
          >
            <ChannelRing :channel="channel" :on="demo.on[window] === channel" />
          </button>
        </div>
        <svg
          v-for="{ from, span, channel } in cords"
          :key="`${String(from)} ${String(span)}`"
          class="cord"
          viewBox="0 0 100 40"
          preserveAspectRatio="none"
          aria-hidden="true"
          :data-channel="channel"
          :style="{ '--from': from, '--span': span, '--at': channel }"
        >
          <path d="M0 0C0 46 100 46 100 0" />
          <path
            v-if="demo.flash > 0 && demo.on.one === channel"
            :key="demo.flash"
            class="said"
            d="M0 0C0 46 100 46 100 0"
          />
        </svg>
      </div>
      <!-- The page's own cord, which goes on down its margin to what listens there. -->
      <svg
        class="cord leaving"
        viewBox="0 0 100 100"
        preserveAspectRatio="none"
        aria-hidden="true"
        data-channel="1"
      >
        <path d="M100 0C100 80 0 20 0 100" />
        <path
          v-if="demo.flash > 0 && demo.on.one === 1"
          :key="demo.flash"
          class="said"
          d="M100 0C100 80 0 20 0 100"
        />
      </svg>
    </div>
  </section>
</template>

<style scoped>
.desk {
  --dot: 36px;

  container-type: inline-size;
}

button {
  padding: 0;
  border: 0;
  background: none;
  color: inherit;
  cursor: pointer;
}

.soft {
  color: var(--soft);
}

.choice {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 0 14px;
  margin-bottom: 8px;
  font-size: 16px;
}

.choice button {
  min-height: 44px;
  font: 600 16px var(--sans);
}

.choice [aria-pressed='true'] {
  text-decoration: underline 2px;
  text-underline-offset: 5px;
}

.windows {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 14px 20px;
}

.window {
  display: flex;
  flex-direction: column;
  border-radius: 8px;
  overflow: hidden;
  background: #fff;
  color: #1b1f24;
  font:
    14px/1.4 'Segoe UI Variable Text',
    'Segoe UI',
    system-ui,
    sans-serif;
}

.window:first-child {
  grid-column: 1 / -1;
}

.title {
  display: flex;
  align-items: center;
  justify-content: space-between;
  height: 33px;
  padding: 0 12px;
  border-bottom: 1px solid #dfe5e6;
  background: #eef2f2;
  font-size: 13px;
}

.title svg {
  fill: none;
  stroke: currentcolor;
}

table {
  font-size: 14px;
  line-height: 1.4;
  font-variant-numeric: tabular-nums;
}

.window :is(th, td) {
  padding: 0 12px;
  border-bottom: 1px solid #e3e8ee;
  vertical-align: middle;
  white-space: nowrap;
}

.window thead th {
  padding: 8px 12px;
  border-bottom: 1px solid #d0d7de;
  font-weight: 600;
}

.window td {
  height: 45px;
}

tbody tr {
  position: relative;
}

tbody tr:has([aria-pressed='true']) {
  background: #d8e7fb;
}

td button {
  min-height: 44px;
  font: inherit;
}

/* The whole row picks it. */
td button::after {
  position: absolute;
  inset: 0;
  content: '';
}

.views {
  display: grid;
  flex: 1;
}

.views > * {
  grid-area: 1 / 1;
}

.away {
  visibility: hidden;
}

.view {
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding: 12px 16px;
}

.chart {
  justify-content: space-between;
}

.chart svg {
  display: block;
  width: 100%;
  height: 112px;
}

polyline {
  fill: none;
  stroke: #2f7de1;
  stroke-width: 2;
  vector-effect: non-scaling-stroke;
}

.name {
  font-size: 24px;
  line-height: 1.2;
  font-weight: 600;
}

.note,
.dim {
  color: #5a6470;
}

ul {
  font-variant-numeric: tabular-nums;
}

li {
  display: flex;
  justify-content: space-between;
  gap: 12px;
  padding: 5px 0;
}

.tight li {
  padding: 2px 0;
}

.ask {
  color: #b42318;
}

.bid {
  color: #1a6b34;
}

.status {
  /* Room for the longest of what is said, so that a click never moves the page. */
  min-height: 3.2em;
  margin-top: 16px;
  line-height: 1.5;
}

/* Qordia's dock, at the bottom edge, with a ring for each window's channel. */
.dock {
  position: relative;
  display: flex;
  margin-top: 10px;
  margin-bottom: 34px;
  padding: 10px 0 8px;
  border-radius: 6px;
  background: var(--deep);
}

.here {
  display: grid;
  flex: none;
  justify-items: center;
  align-content: space-between;
  width: 92px;
  padding-bottom: 9px;
  border-right: 1px solid rgb(255 255 255 / 22%);
}

.channels {
  position: relative;
  display: grid;
  flex: 1;
  grid-template-columns: repeat(3, minmax(0, 1fr));
}

.entry {
  display: grid;
  grid-template-columns: repeat(3, var(--dot));
  justify-content: center;
}

.owner {
  grid-column: 1 / -1;
  font-size: 15px;
  line-height: 20px;
  font-weight: 600;
  text-align: center;
  white-space: nowrap;
}

.entry button {
  display: grid;
  place-items: center;
  height: 44px;
}

.entry button:not([aria-pressed='true'], :hover) {
  color: var(--soft);
}

.cord {
  position: absolute;
  top: calc(100% - 9px);
  left: calc(100% / 6 + var(--from) * 100% / 3 + (var(--at) - 2) * var(--dot));
  width: calc(var(--span) * 100% / 3);
  height: 40px;
  overflow: visible;
  pointer-events: none;
}

.channels .cord {
  top: calc(100% - 9px);
}

/* `--reach` is how far left of the desk the page's cord goes, and `--end` how far below it. */
.leaving {
  top: calc(100% - 17px);
  right: calc(100% - 46px);
  left: auto;
  width: calc(46px + var(--reach));
  height: calc(17px + 34px + var(--end));
}

.cord path {
  fill: none;
  stroke: var(--channel);
  stroke-linecap: round;
  stroke-width: 4;
  vector-effect: non-scaling-stroke;
}

.cord .said {
  opacity: 0;
  stroke: #fff;
  animation: said 700ms ease-out;
}

@keyframes said {
  0%,
  40% {
    opacity: 1;
  }

  to {
    opacity: 0;
  }
}

@media (prefers-reduced-motion: reduce) {
  .cord .said {
    animation: none;
  }
}

@container (max-width: 700px) {
  .status {
    min-height: 4.5em;
  }
}

@container (max-width: 460px) {
  .desk > * {
    --dot: 29px;
  }

  .here {
    width: 66px;
  }

  .leaving {
    right: calc(100% - 33px);
    width: calc(33px + var(--reach));
  }

  .owner {
    font-size: 13px;
  }

  .status {
    min-height: 6em;
  }
}
</style>
