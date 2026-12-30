import { app, windows } from '@qordia/platform';

/** A view of the app, with made-up rows. */
interface View {
  title: string;
  columns: string[];
  rows: string[][];
}

const OPEN: View = {
  title: 'Open orders',
  columns: ['Side', 'Instrument', 'Quantity', 'Limit'],
  rows: [
    ['Buy', 'AAPL', '100', '189.20'],
    ['Sell', 'MSFT', '40', '402.75'],
  ],
};
/** The views that have a route. The app's first page shows the open orders. */
const VIEWS: Record<string, View> = {
  '#/filled': {
    title: 'Filled orders',
    columns: ['Side', 'Instrument', 'Quantity', 'Price'],
    rows: [['Buy', 'NVDA', '25', '131.10']],
  },
  '#/limits': {
    title: 'Limits',
    columns: ['Instrument', 'At most'],
    rows: [
      ['AAPL', '1,000'],
      ['MSFT', '500'],
    ],
  },
};

function cells(tag: 'th' | 'td', texts: string[]): HTMLElement[] {
  return texts.map((text) => {
    const cell = document.createElement(tag);
    cell.textContent = text;
    return cell;
  });
}

function show({ title, columns, rows }: View): void {
  // The window's title too, as the app's manifest entry has `"window": { "title": "page" }`.
  document.title = title;
  document.querySelector('#view')?.replaceChildren(title);
  document.querySelector('#columns')?.replaceChildren(...cells('th', columns));
  const made = rows.map((texts) => {
    const row = document.createElement('tr');
    row.append(...cells('td', texts));
    return row;
  });
  document.querySelector('#rows')?.replaceChildren(...made);
}

/** Opens the other views as tabs of this window, unless they are there or the desk is bringing them back. */
async function openOthers(): Promise<void> {
  const isBack = (await app.getSavedState()) !== null;
  await app.onSaveState(() => ({ hasOthers: true }));
  if (isBack || (await windows.list()).length > 1) return;
  const { instanceId } = await windows.current();
  for (const route of Object.keys(VIEWS)) {
    await windows.open('orders', { route, tabWith: instanceId });
  }
  await windows.focus(instanceId);
}

const view = VIEWS[location.hash];
show(view ?? OPEN);
if (!view) await openOthers();
