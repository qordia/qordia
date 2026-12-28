/**
 * A model's Markdown as elements. What a model writes may come from data that it read, so there is no
 * HTML in it, no image, which would tell a server something, and no link to follow: each shows as text.
 */
import { type Token, type Tokens, marked } from 'marked';

import { el } from './dom';

/** Tokens that go into an element. */
interface Work {
  into: HTMLElement;
  tokens: Token[];
}

/** Fills `into` with `markdown`. */
export function drawMarkdown(into: HTMLElement, markdown: string): void {
  into.replaceChildren();
  const work: Work[] = [{ into, tokens: marked.lexer(markdown) }];
  for (let next = work.shift(); next !== undefined; next = work.shift()) {
    for (const token of next.tokens) work.push(...draw(next.into, token));
  }
}

/** The tags of the tokens that hold others. */
const TAGS: Partial<Record<string, keyof HTMLElementTagNameMap>> = {
  paragraph: 'p',
  heading: 'h3',
  blockquote: 'blockquote',
  strong: 'strong',
  em: 'em',
  del: 'del',
  text: 'span',
  link: 'span',
};

/** Puts `token` into `into`, and answers what goes into what it made. */
function draw(into: HTMLElement, token: Token): Work[] {
  switch (token.type) {
    case 'space':
    case 'def':
      return [];
    case 'br':
      into.append(el('br', ''));
      return [];
    case 'hr':
      into.append(el('hr', ''));
      return [];
    case 'code':
      into.append(el('pre', '', (token as Tokens.Code).text));
      return [];
    case 'codespan':
      into.append(el('code', '', (token as Tokens.Codespan).text));
      return [];
    case 'list':
      return drawList(into, token as Tokens.List);
    case 'table':
      return drawTable(into, token as Tokens.Table);
    default:
      return drawText(into, token);
  }
}

function drawText(into: HTMLElement, token: Token): Work[] {
  const tag = TAGS[token.type];
  const tokens = 'tokens' in token ? token.tokens : undefined;
  if (tag === undefined || tokens === undefined) {
    const plain = token.type === 'text' || token.type === 'escape';
    into.append(plain ? (token as Tokens.Text).text : token.raw);
    return [];
  }
  const made = el(tag, '');
  into.append(made);
  if (token.type === 'link') {
    const { href, text } = token as Tokens.Link;
    if (href !== text) into.append(` (${href})`);
  }
  return [{ into: made, tokens }];
}

function drawList(into: HTMLElement, { ordered, start, items }: Tokens.List): Work[] {
  const list = el(ordered ? 'ol' : 'ul', '');
  if (list instanceof HTMLOListElement && typeof start === 'number') list.start = start;
  into.append(list);
  return items.map(({ tokens }) => {
    const item = el('li', '');
    list.append(item);
    return { into: item, tokens };
  });
}

function drawTable(into: HTMLElement, { header, rows }: Tokens.Table): Work[] {
  const table = el('table', '');
  into.append(table);
  return [header, ...rows].flatMap((cells, index) => {
    const row = el('tr', '');
    table.append(row);
    return cells.map(({ tokens }) => {
      const cell = el(index === 0 ? 'th' : 'td', '');
      row.append(cell);
      return { into: cell, tokens };
    });
  });
}
