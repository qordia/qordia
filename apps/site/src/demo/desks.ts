/** The made-up desks of the home page's demo. */
import type { Context } from '@finos/fdc3-context';
import type { App, PlatformManifest } from '@qordia/protocol';

/** The demo's windows, from left to right. The first is the list people click in. */
export const WINDOWS = ['one', 'two', 'three'] as const;
export type Window = (typeof WINDOWS)[number];

/** A row of the list, and what the other two windows show of it. */
interface Row {
  id: string;
  cells: [string, string, string];
  /** What the second window charts. */
  past: number[];
  /** The note under the chart. */
  note: string;
  /** What the third window lists, with the rows that matter less dimmed. */
  lines: { left: string; right: string; tone: 'ink' | 'dim' | 'ask' | 'bid' }[];
}

export interface DemoDesk {
  name: string;
  titles: Record<Window, string>;
  /** What a row is: a customer. */
  row: string;
  columns: [string, string, string, string];
  rows: Row[];
  /** The row picked as the desk opens. */
  first: string;
  chart: string;
  context(row: string): Context;
}

interface Customer extends Pick<Row, 'id' | 'past'> {
  plan: string;
  since: string;
  open: string[];
  closed: string[];
}

const customer = ({ id, plan, since, past, open, closed }: Customer): Row => ({
  id,
  cells: [plan, since, String(past.at(-1))],
  past,
  note: `${String(past.at(-1))} orders this month, ${String(past.at(-2))} last month`,
  lines: [
    ...open.map((left) => ({ left, right: 'Open', tone: 'ink' as const })),
    ...closed.map((left) => ({ left, right: 'Closed', tone: 'dim' as const })),
  ],
});

const support: DemoDesk = {
  name: 'a support desk',
  titles: { one: 'Customers', two: 'Orders', three: 'Tickets' },
  row: 'customer',
  columns: ['Customer', 'Plan', 'Since', 'Orders'],
  first: 'Elm Bakery',
  chart: 'orders a month for a year',
  context: (name) => ({ type: 'fdc3.organization', name, id: { crm: name } }),
  rows: [
    customer({
      id: 'Mill Vets',
      plan: 'Team',
      since: '2021',
      past: [6, 8, 7, 9, 11, 10, 12, 11, 14, 13, 12, 18],
      open: ['Booking page is slow', 'Add a second clinic'],
      closed: ['Reset a password', 'Change the logo'],
    }),
    customer({
      id: 'Castle Print',
      plan: 'Solo',
      since: '2023',
      past: [15, 16, 13, 14, 12, 13, 10, 11, 8, 9, 7, 9],
      open: ['Invoice is missing', 'Wrong address on file'],
      closed: ['Cannot sign in'],
    }),
    customer({
      id: 'Elm Bakery',
      plan: 'Team',
      since: '2019',
      past: [12, 11, 15, 14, 20, 18, 22, 21, 26, 24, 29, 31],
      open: ['Export the order list'],
      closed: ['Add a delivery day', 'Two orders merged', 'Card was declined'],
    }),
    customer({
      id: 'Hill Cycles',
      plan: 'Solo',
      since: '2024',
      past: [5, 9, 6, 10, 4, 8, 3, 7, 4, 6, 5, 6],
      open: ['Change the billing date'],
      closed: ['Print a returns label'],
    }),
  ],
};

/** A trade, with the prices around its own. `digits` is how many decimals the pair's prices have. */
function trade(id: string, side: string, amount: string, past: number[], digits: number): Row {
  const price = past.at(-1) ?? 0;
  const show = (value: number): string => value.toFixed(digits);
  return {
    id,
    cells: [side, amount, show(price)],
    past,
    note: `Low ${show(Math.min(...past))}, high ${show(Math.max(...past))}`,
    lines: [3, 2, 1, -1, -2, -3].map((step) => ({
      left: show(price + step * 10 ** -digits),
      right: `${String(2 * Math.abs(step) + 1)}m`,
      tone: step > 0 ? 'ask' : 'bid',
    })),
  };
}

const trading: DemoDesk = {
  name: 'a trading desk',
  titles: { one: 'Blotter', two: 'Chart', three: 'Ladder' },
  row: 'pair',
  columns: ['Pair', 'Side', 'Amount', 'Price'],
  first: 'EUR/USD',
  chart: 'price over 12 sessions',
  context: (name) => ({ type: 'fdc3.instrument', name, id: { ticker: name.replace('/', '') } }),
  rows: [
    trade(
      'AUD/USD',
      'Buy',
      '1,000,000',
      [
        0.6571, 0.6584, 0.6579, 0.6593, 0.6598, 0.659, 0.6603, 0.6609, 0.6601, 0.6615, 0.6608,
        0.6612,
      ],
      4,
    ),
    trade(
      'EUR/USD',
      'Buy',
      '2,500,000',
      [
        1.0791, 1.0786, 1.0803, 1.0798, 1.0817, 1.0809, 1.0824, 1.0819, 1.0833, 1.0827, 1.0838,
        1.0842,
      ],
      4,
    ),
    trade(
      'GBP/USD',
      'Sell',
      '800,000',
      [
        1.2789, 1.2776, 1.2783, 1.2764, 1.2752, 1.2758, 1.2739, 1.2744, 1.2727, 1.2733, 1.2711,
        1.2715,
      ],
      4,
    ),
    trade(
      'USD/JPY',
      'Sell',
      '400,000',
      [149.48, 149.79, 149.55, 149.86, 149.41, 149.63, 149.2, 149.5, 149.16, 149.4, 149.35, 149.62],
      2,
    ),
  ],
};

export const DESKS = [support, trading] as const;

/** The desk's agent, and the page itself, which hears the desk as a window does. */
export const AGENT = 'assistant';
export const PAGE = 'page';

/** The app in `window`. */
export const appIn = ({ titles }: DemoDesk, window: Window): string => titles[window].toLowerCase();

/** The tools the desk's manifest lists for its agent. */
export const LISTED = ['get_context', 'find_apps', 'open_app'];

/** The tools a visitor may try as the agent, and what each does. */
export const TOOLS = [
  { name: 'get_context', does: 'Reads what the person picked' },
  { name: 'find_apps', does: 'Lists the apps on the desk' },
  { name: 'open_app', does: 'Would open an app, which is a change' },
  { name: 'list_windows', does: "Only reads, but isn't on its list" },
];

/** The desk's manifest. */
export function manifest(desk: DemoDesk): PlatformManifest {
  const app = (appId: string, title: string, more: Partial<App>): App => ({
    appId,
    title,
    type: 'web',
    details: { url: `${appId}.html` },
    ...more,
  });
  // What the dock has, to put windows on channels.
  const moves: Partial<App> = { permissions: ['channels.manage'] };
  return {
    platform: { id: 'demo', name: 'Demo' },
    apps: [
      ...WINDOWS.map((window) => app(appIn(desk, window), desk.titles[window], moves)),
      app(PAGE, 'This page', moves),
      app(AGENT, 'Assistant', {
        permissions: ['apps.launch'],
        interop: { userChannels: { listensFor: [desk.context(desk.first).type] } },
        agent: { tools: LISTED },
      }),
    ],
  };
}
