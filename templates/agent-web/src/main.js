// {{title}}, an agent of the desk, as a page with a chat.
import { getAgent } from '@finos/fdc3';
import { agent, gateway } from '@qordia/platform';

import { startChat } from './assistant.js';

const chat = document.getElementById('chat');
const form = document.getElementById('ask');
const stop = document.getElementById('stop');

/** Adds a line to the conversation, and gives it. */
function line(text, kind) {
  const paragraph = document.createElement('p');
  paragraph.className = kind;
  paragraph.textContent = text;
  chat.append(paragraph);
  paragraph.scrollIntoView();
  return paragraph;
}

const starting = getAgent().then((fdc3) => startChat({ fdc3, agent, gateway }));
starting.catch((error) => line(error.message, 'error'));

/** Shows the answer to `question` as it comes. */
async function answer(question, signal) {
  const ask = await starting;
  let paragraph;
  for await (const part of ask(question, signal)) {
    if ('tool' in part) {
      line(`Using ${part.tool}`, 'tool');
      paragraph = undefined;
    } else {
      paragraph ??= line('', 'answer');
      paragraph.append(part.text);
      paragraph.scrollIntoView();
    }
  }
}

let stopping;
stop.addEventListener('click', () => stopping?.abort(new Error('Stopped.')));

form.addEventListener('submit', async (event) => {
  event.preventDefault();
  const { question } = form.elements;
  if (question.value.trim() === '' || stopping !== undefined) return;
  line(question.value, 'question');
  stopping = new AbortController();
  stop.disabled = false;
  const asked = question.value;
  question.value = '';
  try {
    await answer(asked, stopping.signal);
  } catch (error) {
    line(error.message, 'error');
  }
  stopping = undefined;
  stop.disabled = true;
});
