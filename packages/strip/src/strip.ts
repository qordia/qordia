import { direction } from '@qordia/i18n';
import type { StripAsk, StripLayout, StripState, StripTab } from '@qordia/protocol';

import { dragTabs } from './drag';
import { switchOf } from './switch';

type Ask = (ask: StripAsk) => void;

/** What the page has of a tab. */
interface Parts {
  tab: HTMLElement;
  icon: HTMLImageElement;
  title: HTMLElement;
  channel: HTMLElement;
  close: HTMLElement;
}

type Tabs = ReadonlyMap<string, Parts>;

/**
 * Has `list`, a `tablist`, show the tabs of the state that the answer is called with, and tells `ask`
 * what the user asks of them, and `lay` where they are. The Tab key stops at the list once: the arrow keys
 * go along it.
 */
export function createStrip(
  list: HTMLElement,
  ask: Ask,
  lay: (layout: StripLayout) => void,
): (state: StripState) => void {
  let tabs: Tabs = new Map();
  let shown: string | undefined;
  const front = () => (shown === undefined ? undefined : tabs.get(shown));
  let clicked = false;
  /** The pointer closes the tab of `instanceId`, and leaves the keyboard to the page that then shows. */
  const close = (instanceId: string) => {
    clicked = true;
    ask({ instanceId, what: 'close' });
  };
  let laid = '';
  const layOut = () => {
    const middles = [...tabs.values()].map(({ tab }) => middleOf(tab));
    if (String(middles) !== laid) {
      laid = String(middles);
      lay({ middles });
    }
  };
  // The keyboard comes to the page. It may be another tab that had it last.
  window.addEventListener('focus', () => {
    front()?.tab.focus();
  });
  window.addEventListener('resize', layOut);
  list.addEventListener('scroll', layOut);
  document.addEventListener('contextmenu', (event) => {
    event.preventDefault();
  });
  list.addEventListener('keydown', (event) => {
    press(event, tabs, ask);
  });
  dragTabs(list, () => tabs, ask);
  return (state) => {
    const focused = [...tabs.keys()].find((id) => hasKeyboard(tabs, id));
    const before = String([shown, ...tabs.keys()]);
    speak(list, state);
    tabs = new Map(
      state.tabs.map((tab, index) => {
        const parts = tabs.get(tab.instanceId) ?? makeTab(tab.instanceId, ask, close);
        fill(parts, tab, state, index);
        return [tab.instanceId, parts];
      }),
    );
    ({ shown } = state);
    if (clicked && shown !== undefined) {
      ask({ instanceId: shown, what: 'page' });
    }
    clicked = false;
    // Else the strip stays where the user has scrolled it.
    if (String([shown, ...tabs.keys()]) !== before) {
      // The keyboard leaves a tab as it goes to another place, or goes.
      list.replaceChildren(...[...tabs.values()].map(({ tab }) => tab));
      if (focused !== undefined) {
        (tabs.get(focused) ?? front())?.tab.focus();
      }
      front()?.tab.scrollIntoView({ block: 'nearest', inline: 'nearest' });
    }
    layOut();
  };
}

function hasKeyboard(tabs: Tabs, id: string): boolean {
  return tabs.get(id)?.tab === document.activeElement;
}

/** The middle of `tab`, in the physical pixels that the desk counts in. */
function middleOf(tab: HTMLElement): number {
  const { left, width } = tab.getBoundingClientRect();
  return Math.round((left + width / 2) * devicePixelRatio);
}

/** Does what the key of `event` does with the one of `tabs` that has the keyboard, if anything. */
function press(event: KeyboardEvent, tabs: Tabs, ask: Ask): void {
  const ids = [...tabs.keys()];
  const at = ids.findIndex((id) => hasKeyboard(tabs, id));
  const id = ids[at];
  if (id === undefined) {
    return;
  }
  const what = isHeld(event) ? undefined : KEYS[event.key];
  const to = goesTo(event, at, ids.length);
  const next = to === undefined ? undefined : ids[to];
  if (what !== undefined) {
    ask({ instanceId: id, what });
  } else if (next !== undefined) {
    tabs.get(next)?.tab.focus();
    ask({ instanceId: next, what: 'show' });
  } else {
    return;
  }
  event.preventDefault();
}

/** Has the page say what it does in the language of the desk. */
function speak(list: HTMLElement, { lang, label }: StripState): void {
  Object.assign(document.documentElement, { lang, dir: direction(lang) });
  list.setAttribute('aria-label', label);
}

/** What each key does with the tab that has the keyboard. */
const KEYS: Partial<Record<string, StripAsk['what']>> = {
  Enter: 'page',
  ' ': 'page',
  Escape: 'page',
  F6: 'page',
  Delete: 'close',
};

/** Whether the key of `event` goes with another, and so is not for a tab. */
function isHeld({ altKey, ctrlKey, metaKey, shiftKey }: KeyboardEvent): boolean {
  return altKey || ctrlKey || metaKey || shiftKey;
}

/** The place of the tab, of `count`, that the key of `event` goes to from the one at `at`, if to any. */
function goesTo(event: KeyboardEvent, at: number, count: number): number | undefined {
  const [before, after] = [(at + count - 1) % count, (at + 1) % count];
  const [left, right] = document.documentElement.dir === 'rtl' ? [after, before] : [before, after];
  const asked = switchOf(event);
  if (asked !== undefined) {
    const beside = { previous: before, next: after, place: asked.index, strip: undefined };
    return beside[asked.to];
  }
  if (isHeld(event)) {
    return undefined;
  }
  const places: Partial<Record<string, number>> = {
    ArrowLeft: left,
    ArrowRight: right,
    Home: 0,
    End: count - 1,
  };
  return places[event.key];
}

function element<Tag extends 'div' | 'span' | 'img'>(
  tag: Tag,
  className: string,
): HTMLElementTagNameMap[Tag] {
  return Object.assign(document.createElement(tag), { className });
}

/** The tab of the app instance `instanceId`, which says nothing yet. A click may `shut` it. */
function makeTab(instanceId: string, ask: Ask, shut: (instanceId: string) => void): Parts {
  const parts = {
    tab: element('div', 'tab'),
    icon: element('img', 'icon'),
    title: element('span', 'title'),
    channel: element('span', 'channel'),
    close: element('span', 'close'),
  };
  const { tab, icon, title, channel, close } = parts;
  tab.setAttribute('role', 'tab');
  icon.alt = '';
  channel.setAttribute('role', 'img');
  close.setAttribute('aria-hidden', 'true');
  close.textContent = '✕';
  tab.append(icon, title, channel, close);
  tab.addEventListener('click', ({ target }) => {
    if (target === close) {
      shut(instanceId);
    } else {
      ask({ instanceId, what: 'page' });
    }
  });
  tab.addEventListener('auxclick', ({ button }) => {
    if (button === 1) {
      shut(instanceId);
    }
  });
  tab.addEventListener('contextmenu', ({ clientX, clientY }) => {
    const [x, y] = [Math.round(clientX), Math.round(clientY)];
    const rightToLeft = document.documentElement.dir === 'rtl';
    ask({ instanceId, what: 'menu', menu: { x, y, rightToLeft } });
  });
  return parts;
}

/** Has the tab of `parts` say what `of` has, the one of `state` at `index`. */
function fill(parts: Parts, of: StripTab, state: StripState, index: number): void {
  const { tab, icon, title, channel, close } = parts;
  const isShown = of.instanceId === state.shown;
  tab.setAttribute('aria-selected', String(isShown));
  tab.tabIndex = isShown ? 0 : -1;
  tab.classList.toggle('agent', of.byAgent);
  const count = state.tabs.length;
  tab.classList.toggle('before', state.dropAt === index);
  tab.classList.toggle('after', index === count - 1 && state.dropAt === count);
  title.textContent = title.title = of.title;
  icon.hidden = of.icon === undefined;
  // Setting the same address again would load it again.
  if (of.icon !== undefined && icon.getAttribute('src') !== of.icon) {
    icon.src = of.icon;
  }
  channel.hidden = of.channel === undefined;
  channel.title = of.channel?.name ?? '';
  channel.setAttribute('aria-label', channel.title);
  channel.style.backgroundColor = of.channel?.color ?? '';
  close.hidden = state.close === undefined;
  close.title = state.close ?? '';
}
