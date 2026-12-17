import { TICKERS, linkInstruments } from './instrument.js';

const root = document.getElementById('root');
const heading = document.createElement('h1');
heading.textContent = document.title;
const output = document.createElement('output');
const picked = document.createElement('p');
picked.append('Picked in another app: ', output);
const buttons = TICKERS.map((ticker) => {
  const button = document.createElement('button');
  button.textContent = ticker;
  button.dataset.ticker = ticker;
  button.disabled = true;
  return button;
});
root.append(heading, ...buttons, picked);

const share = await linkInstruments((ticker) => {
  output.textContent = ticker;
});
for (const button of buttons) {
  button.addEventListener('click', () => share(button.dataset.ticker));
  button.disabled = false;
}
