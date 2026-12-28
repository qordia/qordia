// @vitest-environment happy-dom
import { expect, it } from 'vitest';

import { drawMarkdown } from './markdown';

function drawn(markdown: string): string {
  const into = document.createElement('div');
  drawMarkdown(into, markdown);
  return into.innerHTML;
}

it.each([
  [
    'a **b** *c* ~~d~~ `e<f>`',
    '<p>a <strong>b</strong> <em>c</em> <del>d</del> <code>e&lt;f&gt;</code></p>',
  ],
  ['# Title', '<h3>Title</h3>'],
  ['> said', '<blockquote><p>said</p></blockquote>'],
  ['```js\n<b>\n```', '<pre>&lt;b&gt;</pre>'],
  ['3. three\n4. four', '<ol start="3"><li>'],
  ['- a\n- b', '<ul><li>'],
  ['| a | b |\n|---|---|\n| 1 | 2 |', '<table><tr><th>'],
  ['one  \ntwo', '<br>'],
  ['---', '<hr>'],
  ['a & b < c', 'a &amp; b &lt; c'],
])('draws %j', (markdown, html) => {
  expect(drawn(markdown)).toContain(html);
});

it('shows HTML, images and links as text, which reaches no server and leads nowhere', () => {
  const html = drawn(
    [
      '<img src="https://evil.example/?q=1" onerror="steal()">',
      '![chart](https://evil.example/?q=2)',
      '[your desk](https://evil.example/?q=3) and https://evil.example/?q=4',
      '[run](javascript:steal())',
    ].join('\n\n'),
  );
  expect(html).not.toMatch(/<(?:img|a|script|iframe)\b/);
  for (const q of [1, 2, 3, 4]) expect(html).toContain(`https://evil.example/?q=${String(q)}`);
  expect(html).toContain('(javascript:steal())');
});

it('draws each piece of an answer in place of the one before', () => {
  const into = document.createElement('div');
  drawMarkdown(into, '- a');
  drawMarkdown(into, '- a\n- b');
  expect(into.querySelectorAll('li')).toHaveLength(2);
});
