import { tokenVar } from '@qordia/ui-kit';

const border = tokenVar('color.border');
const muted = tokenVar('color.textMuted');
const hover = tokenVar('color.surfaceHover');
const mono = tokenVar('font.family.mono');
const small = tokenVar('font.size.sm');
const strong = tokenVar('font.weight.strong');
const xs = tokenVar('space.xs');
const sm = tokenVar('space.sm');
const md = tokenVar('space.md');
const lg = tokenVar('space.lg');
const faint = `color-mix(in srgb, ${border} 45%, transparent)`;
/** A quiet line between the parts of the window. */
const line = `1px solid ${faint}`;

/** The window's look, over that of the UI kit. */
export const STYLE = `
html, body { height: 100%; }
body { display: grid; grid-template-rows: auto minmax(0, 1fr) auto; }
.unseen { position: absolute; width: 1px; height: 1px; margin: 0; overflow: hidden; clip-path: inset(50%); }
.muted { margin: 0; color: ${muted}; }

.bar { display: flex; align-items: center; gap: ${xs}; padding: ${sm} ${md} ${sm} ${xs}; border-bottom: ${line}; }
.bar button { padding: ${xs} ${sm}; }
.bar button:disabled { color: ${muted}; background: none; cursor: default; }
.bar span {
  margin-inline-start: auto;
  overflow: hidden;
  color: ${muted};
  font-size: ${small};
  text-overflow: ellipsis;
  white-space: nowrap;
}

.conversation {
  display: flex;
  flex-direction: column;
  gap: ${md};
  padding: ${lg} ${md};
  overflow-y: auto;
  outline-offset: -2px;
}
.conversation > * { flex: none; margin: 0; overflow-wrap: anywhere; }
.question {
  align-self: flex-end;
  max-width: 85%;
  padding: ${sm} ${md};
  border-radius: ${tokenVar('radius.lg')};
  border-end-end-radius: 2px;
  background: ${tokenVar('color.surfaceSelected')};
  color: ${tokenVar('color.textOnSelected')};
  white-space: pre-wrap;
}
.answer > * { margin: 0 0 ${sm}; }
.answer > :last-child { margin: 0; }
.answer :is(ul, ol) { padding-inline-start: 20px; }
.answer h3 { font-size: 1em; font-weight: ${strong}; }
.answer blockquote { padding-inline-start: ${md}; border-inline-start: 2px solid ${border}; }
.answer code, .answer pre { font-family: ${mono}; font-size: ${small}; }
.answer pre { padding: ${sm}; overflow: auto; border-radius: ${tokenVar('radius.sm')}; background: ${hover}; }
.answer table { display: block; overflow-x: auto; border-collapse: collapse; }
.answer :is(th, td) { padding: ${xs} ${md} ${xs} 0; border-bottom: ${line}; text-align: start; }

.steps {
  display: grid;
  gap: 2px;
  padding: 0;
  padding-inline-start: ${md};
  border-inline-start: 2px solid ${faint};
  list-style: none;
}
.steps summary {
  display: flex;
  align-items: baseline;
  gap: ${sm};
  padding: 2px ${xs};
  border-radius: ${tokenVar('radius.sm')};
  color: ${muted};
  cursor: pointer;
}
.steps summary:hover { background: ${hover}; }
.steps summary::after { content: '›'; margin-inline-start: auto; }
.steps details[open] summary::after { transform: rotate(90deg); }
.steps .muted { padding: 0 ${xs}; }
.steps .waits { color: ${tokenVar('color.text')}; font-weight: ${strong}; }
.steps .failed { color: ${tokenVar('color.warning')}; }
.steps pre {
  max-height: 160px;
  margin: ${xs} 0 ${sm};
  padding: ${sm};
  overflow: auto;
  border-radius: ${tokenVar('radius.sm')};
  background: ${hover};
  font: ${small}/1.45 ${mono};
  white-space: pre-wrap;
}

.start { display: grid; gap: ${sm}; margin-block: auto; }
.start h1 { margin: 0; font-size: ${tokenVar('font.size.lg')}; font-weight: ${strong}; }
.start p { margin: 0 0 ${sm}; color: ${muted}; }
.start button { padding: ${sm} ${md}; text-align: start; }

.card {
  display: grid;
  gap: ${sm};
  padding: ${md};
  border: 1px solid ${border};
  border-radius: ${tokenVar('radius.lg')};
  background: ${tokenVar('color.surfaceRaised')};
}
.card h2 { margin: 0; font-size: 1em; font-weight: ${strong}; }
.card :is(p, blockquote) { margin: 0; }
.card code { font: ${small} ${mono}; user-select: all; }
.card blockquote { padding: ${sm}; border-radius: ${tokenVar('radius.sm')}; background: ${hover}; font-size: ${small}; }
.actions { display: flex; flex-wrap: wrap; justify-content: flex-end; gap: ${sm}; }

.kept { padding: 0; list-style: none; }
.kept + button { align-self: start; }
.kept li { display: flex; align-items: center; border-bottom: ${line}; }
.kept .q-flat { display: grid; flex: 1; min-width: 0; padding: ${sm}; text-align: start; }
.kept small { color: ${muted}; font-size: ${small}; }
.kept .q-close { min-width: 28px; min-height: 28px; }

.composer { display: grid; gap: ${sm}; padding: ${sm} ${md} ${md}; border-top: ${line}; }
.composer[hidden], .strip i[hidden] { display: none; }
.strip { display: flex; align-items: center; gap: ${sm}; color: ${muted}; font-size: ${small}; }
.strip b { color: ${tokenVar('color.text')}; font-weight: ${strong}; }
.strip span { flex: 1; min-width: 0; overflow-wrap: anywhere; }
.strip i {
  display: inline-grid;
  place-items: center;
  width: 16px;
  height: 16px;
  border-radius: 50%;
  background: var(--channel, ${border});
  color: #fff;
  font: 600 10px/1 ${tokenVar('font.family.body')};
}
.strip input { margin: 0; margin-inline-end: ${xs}; vertical-align: -2px; accent-color: ${tokenVar('color.accent')}; }
.box {
  display: flex;
  align-items: end;
  gap: ${sm};
  padding: ${xs};
  border: 1px solid ${border};
  border-radius: ${tokenVar('radius.lg')};
}
.box:focus-within { outline: 2px solid ${tokenVar('color.focus')}; outline-offset: 1px; }
.box textarea {
  flex: 1;
  field-sizing: content;
  min-width: 0;
  min-height: 1lh;
  max-height: 30vh;
  padding: ${xs} ${sm};
  border: 0;
  outline: 0;
  background: none;
  color: inherit;
  font: inherit;
  resize: none;
}
.box textarea::placeholder { color: ${muted}; opacity: 1; }
.send {
  border-color: transparent;
  background: ${tokenVar('color.accent')};
  color: ${tokenVar('color.textOnAccent')};
  font-weight: ${strong};
}
`;
