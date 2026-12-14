import { QordiaError, type SettingInfo, type ShortcutInfo, type ThemeState } from '@qordia/module';
import { button, focusKey, tokenVar } from '@qordia/ui-kit';

import type { OwnStrings } from './strings';

const sm = tokenVar('space.sm');
const lg = tokenVar('space.lg');
const muted = tokenVar('color.textMuted');

export const STYLE = `
.q-settings-top { display: flex; align-items: center; gap: ${sm}; padding: ${tokenVar('space.md')} ${lg} 0; }
.q-settings-top .q-heading { padding: 0; }
.q-settings-logo { max-height: 28px; max-width: 120px; }
.q-settings-tabs { display: flex; gap: ${sm}; padding: ${sm} ${lg}; border-bottom: 1px solid ${tokenVar('color.border')}; }
.q-settings-tabs [aria-selected='true'] { text-decoration: underline 2px ${tokenVar('color.accent')}; text-underline-offset: 6px; }
.q-settings-tabs button { padding: ${tokenVar('space.xs')} ${sm}; }
.q-settings-panel { padding: 0 ${lg} ${lg}; }
.q-settings-panel h2 { margin: ${lg} 0 ${sm}; font-size: 1em; font-weight: ${tokenVar('font.weight.strong')}; }
.q-settings-row { display: flex; flex-wrap: wrap; align-items: center; gap: ${sm}; padding: ${tokenVar('space.xs')} 0; }
.q-settings-row > :first-child { flex: 1 1 14rem; }
.q-settings-value { flex: 0 0 12rem; }
.q-settings-value select, .q-settings-value input:not([type='checkbox']) { box-sizing: border-box; width: 100%; }
.q-settings-row p { margin: 0; }
.q-settings-about, .q-settings-from { color: ${muted}; font-size: ${tokenVar('font.size.sm')}; }
.q-settings-from { min-width: 9rem; }
.q-settings-problem { flex-basis: 100%; color: ${tokenVar('color.danger')}; }
.q-settings-problem:empty { display: none; }
`;

/** Where a setting's value or a command's key comes from. */
type Source = SettingInfo['from'] | ShortcutInfo['from'];

/** Where a value comes from, for people. */
function sourceText(source: Source, strings: OwnStrings): string {
  switch (source) {
    case 'desk':
      return strings.text('fromDesk');
    case 'team':
      return strings.text('fromTeam');
    case 'user':
      return strings.text('fromUser');
    default:
      return strings.text('fromDefault');
  }
}

/** What went wrong, for people: the desk's message, as a sentence. */
export function problemOf(error: unknown): string {
  const { message } = QordiaError.from(error);
  return message.charAt(0).toUpperCase() + message.slice(1);
}

/** The page's heading, with the theme's logo for the look `show` is given. */
export function header(strings: OwnStrings): {
  element: HTMLElement;
  show: (look: ThemeState) => void;
} {
  const element = document.createElement('header');
  element.className = 'q-settings-top';
  const logo = document.createElement('img');
  logo.className = 'q-settings-logo';
  const heading = document.createElement('h1');
  heading.className = 'q-heading';
  heading.textContent = strings.text('heading');
  element.append(logo, heading);
  const show = ({ theme }: ThemeState): void => {
    logo.hidden = theme.logo === undefined;
    logo.src = theme.logo ?? '';
    logo.alt = theme.productName;
  };
  return { element, show };
}

/**
 * Tabs, one for each panel, of which the first shows. The arrow keys go from one to the next in
 * the reading direction `dir`.
 */
export function tabs(
  panels: readonly (readonly [string, HTMLElement])[],
  dir: OwnStrings['dir'],
): HTMLElement[] {
  // How far each arrow key goes along the tabs.
  const steps: Readonly<Record<string, number>> =
    dir === 'rtl' ? { ArrowLeft: 1, ArrowRight: -1 } : { ArrowRight: 1, ArrowLeft: -1 };
  const list = document.createElement('div');
  list.className = 'q-settings-tabs';
  list.setAttribute('role', 'tablist');
  const buttons = panels.map(([title, panel], index) => {
    const tab = button(title, 'q-flat', () => {
      pick(index);
    });
    tab.id = `q-settings-tab-${String(index)}`;
    panel.id = `q-settings-panel-${String(index)}`;
    panel.className = 'q-settings-panel';
    panel.tabIndex = 0;
    panel.setAttribute('role', 'tabpanel');
    panel.setAttribute('aria-labelledby', tab.id);
    tab.setAttribute('role', 'tab');
    tab.setAttribute('aria-controls', panel.id);
    return tab;
  });
  const pick = (picked: number): void => {
    buttons.forEach((tab, index) => {
      const shown = index === picked;
      tab.setAttribute('aria-selected', String(shown));
      tab.tabIndex = shown ? 0 : -1;
      const [, panel] = panels[index] ?? [];
      if (panel) panel.hidden = !shown;
    });
    buttons[picked]?.focus();
  };
  list.addEventListener('keydown', (event) => {
    const step = steps[event.key];
    const at = buttons.findIndex((tab) => tab.tabIndex === 0);
    if (step !== undefined) pick((at + step + buttons.length) % buttons.length);
  });
  list.append(...buttons);
  pick(0);
  return [list, ...panels.map(([, panel]) => panel)];
}

/** A setting's or a command's row. */
export interface Row {
  /** What the row shows, such as `acme.toasts.seconds`. */
  id: string;
  /** Tells this row's control from any other's, as a setting and a command may share an id. */
  key: string;
  title: string;
  about?: string | undefined;
  control: HTMLInputElement | HTMLSelectElement;
  from: Source;
  locked: boolean;
  /** Takes the user's own back. */
  reset: () => void;
}

/**
 * `row` as people see it, in `strings`: its name and what it does, its control, where its value
 * comes from or that policy locks it, and Reset while the user has their own, with where to tell
 * them what went wrong.
 */
export function row(
  { id, key, title, about, control, from, locked, reset }: Row,
  strings: OwnStrings,
): {
  element: HTMLElement;
  problem: (text: string) => void;
} {
  const element = document.createElement('div');
  element.className = 'q-settings-row';
  element.dataset['id'] = id;
  control.id = `q-${key}`;
  control.dataset['key'] = key;
  control.disabled = locked;
  const label = document.createElement('label');
  label.textContent = title;
  label.htmlFor = control.id;
  const told = (className: string, text: string): HTMLParagraphElement => {
    const said = document.createElement('p');
    said.className = className;
    said.id = `${control.id}-${className.replace('q-settings-', '')}`;
    said.textContent = text;
    return said;
  };
  const name = document.createElement('div');
  name.append(label, ...(about === undefined ? [] : [told('q-settings-about', about)]));
  const where = told(
    'q-settings-from',
    locked ? strings.text('locked') : sourceText(from, strings),
  );
  const problem = told('q-settings-problem', '');
  problem.setAttribute('role', 'alert');
  const described = [...name.querySelectorAll('p'), where, problem].map((said) => said.id);
  control.setAttribute('aria-describedby', described.join(' '));
  const value = document.createElement('div');
  value.className = 'q-settings-value';
  value.append(control);
  element.append(name, value, where);
  if (from === 'user' && !locked) {
    const back = button(strings.text('reset'), 'q-button', reset);
    back.dataset['key'] = `${key}-reset`;
    back.setAttribute('aria-label', strings.text('resetSetting', { title }));
    element.append(back);
  }
  element.append(problem);
  const tell = (text: string): void => {
    problem.textContent = text;
    control.setAttribute('aria-invalid', String(text !== ''));
  };
  return { element, problem: tell };
}

/** `items` under a heading for each module, in their order, each drawn by `draw`. */
export function sections<T>(
  items: readonly T[],
  moduleOf: (item: T) => { id: string; title: string },
  draw: (item: T) => HTMLElement,
): HTMLElement[] {
  const modules = new Map<string, HTMLElement>();
  for (const item of items) {
    const { id, title } = moduleOf(item);
    let part = modules.get(id);
    if (part === undefined) {
      part = document.createElement('section');
      const heading = document.createElement('h2');
      heading.textContent = title;
      part.append(heading);
      modules.set(id, part);
    }
    part.append(draw(item));
  }
  return [...modules.values()];
}

/** Puts `next` in place of `old`, and gives the keyboard back to it if `old` had it. */
export function replace(old: HTMLElement, next: HTMLElement): void {
  const had = document.activeElement;
  const key = had instanceof HTMLElement && old.contains(had) ? had.dataset['key'] : undefined;
  old.replaceWith(next);
  if (key !== undefined) focusKey(next, key);
}
