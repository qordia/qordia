// {{title}}, an agent of the desk, in a terminal: `npm start` while the desk is open.
import { createInterface } from 'node:readline/promises';
import { stdin, stdout } from 'node:process';

import { connect } from '@qordia/node';

import { startChat } from './assistant.js';

console.log('Joining the desk, which asks you to let this program in.');
const desk = await connect({ appId: '{{name}}' });
const ask = await startChat(desk);

/** Writes the answer to `question` as it comes. */
async function answer(question) {
  for await (const part of ask(question)) {
    stdout.write('tool' in part ? `[${part.tool}]\n` : part.text);
  }
  stdout.write('\n');
}

const terminal = createInterface({ input: stdin, output: stdout, prompt: '> ' });
let open = true;
terminal.once('close', () => (open = false));
terminal.prompt();
for await (const line of terminal) {
  // One question that fails, as when the model is not there, is not the end.
  if (line.trim() !== '') await answer(line).catch((error) => console.error(error.message));
  // Its input may have ended while the agent answered.
  if (open) terminal.prompt();
}
await desk.close();
