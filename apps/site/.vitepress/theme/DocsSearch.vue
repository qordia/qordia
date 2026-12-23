<script setup lang="ts">
import { onMounted, onUnmounted, ref, useTemplateRef } from 'vue';
import { useRouter } from 'vitepress';

import { type Hit, search } from '../../src/search';

const router = useRouter();
const dialog = useTemplateRef('dialog');
const words = ref('');
const hits = ref<Hit[]>([]);
/** What to say when there are no hits to show. */
const said = ref('');

/** Searches, and returns whether the words are still the ones searched for. */
async function find(): Promise<boolean> {
  const asked = words.value.trim();
  if (hits.value.length === 0) said.value = asked === '' ? '' : 'Searching';
  let found: Hit[] = [];
  let none = 'Nothing in the docs says that.';
  try {
    found = asked === '' ? [] : await search(asked);
  } catch (error) {
    console.error(error);
    none = 'The search did not load. Check your connection, then try again.';
  }
  if (asked !== words.value.trim()) return false;
  hits.value = found;
  said.value = asked === '' ? '' : none;
  return true;
}

async function submit(): Promise<void> {
  if (await find()) follow(hits.value[0]);
}

function follow(hit: Hit | undefined): void {
  if (hit === undefined) return;
  dialog.value?.close();
  void router.go(hit.href);
}

function onKey(event: KeyboardEvent): void {
  if (event.key.toLowerCase() !== 'k' || !(event.ctrlKey || event.metaKey)) return;
  event.preventDefault();
  dialog.value?.showModal();
}

onMounted(() => {
  window.addEventListener('keydown', onKey);
});
onUnmounted(() => {
  window.removeEventListener('keydown', onKey);
});
</script>

<template>
  <button
    type="button"
    class="open"
    aria-haspopup="dialog"
    aria-keyshortcuts="Control+K Meta+K"
    @click="dialog?.showModal()"
  >
    <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true">
      <path
        d="M11 11l4 4M12 7A5 5 0 1 1 2 7a5 5 0 0 1 10 0z"
        fill="none"
        stroke="currentColor"
        stroke-width="2"
      />
    </svg>
    Search the docs
  </button>
  <!-- A click on the dialog itself, and not on what is in it, is one on the page behind. -->
  <dialog ref="dialog" aria-label="Search the docs" @click.self="dialog?.close()">
    <form @submit.prevent="submit">
      <input
        v-model="words"
        type="search"
        aria-label="Search the docs"
        placeholder="A word, or a few"
        autofocus
        @input="find"
      />
      <button type="button" @click="dialog?.close()">Close</button>
    </form>
    <ul v-if="hits.length > 0">
      <li v-for="hit in hits" :key="hit.href">
        <a :href="hit.href" @click.prevent="follow(hit)">
          <strong>{{ hit.title }}</strong> <span>{{ hit.page }}</span>
        </a>
      </li>
    </ul>
    <p v-else role="status">{{ said }}</p>
  </dialog>
</template>

<style scoped>
button,
input {
  min-height: 46px;
  border: 2px solid var(--ink);
  border-radius: 4px;
  background: #fff;
  color: inherit;
  font: 17px var(--sans);
}

.open {
  display: flex;
  flex: 1 1 260px;
  align-items: center;
  gap: 10px;
  max-width: 432px;
  padding: 0 14px;
  color: var(--muted);
  cursor: text;
}

svg {
  color: var(--ink);
}

dialog {
  box-sizing: border-box;
  width: min(680px, 100vw - 24px);
  max-height: min(640px, 100vh - 48px);
  margin-top: 24px;
  padding: 0;
  border: 0;
  border-radius: 8px;
  background: #fff;
  color: var(--ink);
}

dialog :focus-visible {
  outline-color: var(--ink);
}

dialog::backdrop {
  background: rgb(7 30 38 / 70%);
}

form {
  display: flex;
  gap: 12px;
  padding: 20px;
}

input {
  flex: 1;
  min-width: 0;
  padding: 0 14px;
}

form button {
  padding: 0 18px;
  font-weight: 600;
  cursor: pointer;
}

ul {
  padding: 0 20px 20px;
}

li a {
  display: block;
  padding: 9px 10px;
  border-radius: 4px;
  color: inherit;
  line-height: 1.4;
  text-decoration: none;
}

li a:is(:hover, :focus-visible) {
  background: var(--panel);
  color: inherit;
}

li span {
  color: var(--muted);
  font-size: 16px;
}

p:not(:empty) {
  padding: 0 20px 20px;
}
</style>
