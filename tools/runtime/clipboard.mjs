// The system's clipboard, for a test. What the user has on it stays in the memory of one process, and
// goes back when the test ends.
import { spawn } from 'node:child_process';
import { once } from 'node:events';

import { powershell, powershellEnv, started } from './programs.mjs';

/**
 * Borrows the clipboard for a test whose every copy has `mark`, a fixed text with no quote, in it.
 * Returns what gives it back, or undefined when it holds more than text, which would not come back
 * whole. What the user copies meanwhile stays.
 * @param {string} mark
 */
export async function borrowClipboard(mark) {
  const script = `
    Add-Type -AssemblyName System.Windows.Forms
    $clipboard = [Windows.Forms.Clipboard]
    $text = 'System.String', 'UnicodeText', 'Text', 'OEMText', 'Locale'
    $held = $clipboard::GetDataObject()
    $more = @($held.GetFormats($false) | Where-Object { $_ -notin $text })
    $was = $clipboard::GetText()
    if ($more.Count -gt 0) { 'more'; [void][Console]::In.ReadLine(); exit }
    'text'
    [void][Console]::In.ReadLine()
    if ($clipboard::GetText() -notlike '*${mark}*') { exit }
    if ($was) { $clipboard::SetText($was) } else { $clipboard::Clear() }`;
  const holder = spawn('powershell', ['-NoProfile', '-Sta', '-Command', script], {
    stdio: ['pipe', 'pipe', 'inherit'],
    env: powershellEnv(),
  });
  let holds = '';
  const says = async () => {
    const said = /** @type {unknown[]} */ (await once(holder.stdout, 'data'));
    holds = String(said[0]).trim();
  };
  await started(holder, 'the process that holds the clipboard', says, () => 'see above');
  const give = async () => {
    const gone = once(holder, 'exit');
    holder.stdin.end('\n');
    await gone;
  };
  if (holds !== 'text') {
    await give();
    return undefined;
  }
  return give;
}

/** The text on the clipboard. */
export function clipboardText() {
  return powershell('Get-Clipboard -Raw').trimEnd();
}

/**
 * Puts `text`, a fixed one with no quote, on the clipboard.
 * @param {string} text
 */
export function setClipboard(text) {
  powershell(`Set-Clipboard '${text}'`);
}
