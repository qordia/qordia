// A minimal client for the DevTools protocol of the runtime's webviews: WebView2 serves it when
// the runtime starts with `--remote-debugging-port` in WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS.
import { setTimeout as sleep } from 'node:timers/promises';

/**
 * @typedef {object} Page
 * @property {string} id
 * @property {string} type
 * @property {string} url
 * @property {string} title
 * @property {string} webSocketDebuggerUrl
 */
/** @typedef {{ result?: { value?: unknown }, exceptionDetails?: unknown }} Evaluated */
/** @typedef {import('@qordia/protocol').WindowInfo} WindowInfo */
/**
 * A message from a page: the reply to a command, with its `id`, or an event, with its `method` and
 * `params`.
 * @typedef {{ id?: number, method?: string, params?: Record<string, unknown>, error?: { message: string }, result?: Evaluated }} Reply
 */

/** The page could not be reached, so nothing was sent to it. */
class Unsent extends Error {}
/** The page gave no answer in time. */
export class Unanswered extends Error {}

/**
 * Calls `check` every `every` ms, by default four times a second, until it returns something, for
 * up to `timeout` ms.
 * @template T
 * @param {() => Promise<T | undefined>} check
 * @param {number} timeout
 * @param {string} missing what failed to happen, for the error
 * @param {number} [every]
 * @returns {Promise<T>}
 */
export async function poll(check, timeout, missing, every = 250) {
  const end = Date.now() + timeout;
  while (Date.now() < end) {
    const found = await check();
    if (found !== undefined) {
      return found;
    }
    await sleep(every);
  }
  throw new Error(`${missing} within ${String(timeout / 1000)} s`);
}

/**
 * The first page whose URL contains `part`, or whose title is `part`, and whose id is not in
 * `skip`, once one is open.
 * @param {number} port
 * @param {string} part
 * @param {number} timeout
 * @param {Set<string>} [skip]
 */
export function page(port, part, timeout, skip = new Set()) {
  const find = async () =>
    (await pages(port)).find(
      (p) => p.type === 'page' && (p.url.includes(part) || p.title === part) && !skip.has(p.id),
    );
  return poll(find, timeout, `no window opened a page at ${part}`);
}

/**
 * The page of the app at `part`, once it can call the runtime. On a slow computer that takes a while
 * after its window opens, as the desk's modules load first.
 * @param {number} port
 * @param {string} part
 * @param {Set<string>} [skip] the ids of pages that are not it
 */
export async function openApp(port, part, skip) {
  const target = await page(port, part, 60_000, skip);
  await until(target, "typeof fdc3 === 'object' && typeof __QORDIA__ === 'object'", 60_000);
  return target;
}

/**
 * Waits until no page has a URL that contains `part`.
 * @param {number} port
 * @param {string} part
 * @param {number} timeout
 */
export async function closed(port, part, timeout) {
  const check = async () =>
    (await pages(port)).some((p) => p.url.includes(part)) ? undefined : true;
  await poll(check, timeout, `the pages at ${part} did not close`);
}

/**
 * @param {number} port
 * @returns {Promise<Page[]>}
 */
export async function pages(port) {
  try {
    const response = await fetch(`http://127.0.0.1:${String(port)}/json/list`);
    return /** @type {Page[]} */ (await response.json());
  } catch {
    // WebView2 has not started yet.
    return [];
  }
}

/**
 * The pages of the strips above the tabs of frames, that of the frame that waits for some among them.
 * @param {number} port
 */
export async function strips(port) {
  return (await pages(port)).filter(({ url }) => url.endsWith('/strip'));
}

/**
 * The page of the strip that has a tab titled `title`, once there is one.
 * @param {number} port
 * @param {string} title
 */
export function stripOf(port, title) {
  const has = `[...document.querySelectorAll('.title')].some((it) => it.textContent === '${title}')`;
  return poll(() => firstWith(strips(port), has), 30_000, `no strip has a tab for ${title}`);
}

/**
 * The first of `there` in which `expression` is true. A page that has crashed does not answer, or goes away.
 * @param {Promise<Page[]>} there
 * @param {string} expression
 */
export async function firstWith(there, expression) {
  for (const target of await there) {
    if (await evaluate(target, expression, 2_000).catch(() => false)) return target;
  }
  return undefined;
}

/**
 * Waits until `expression` is true in the page, not in the empty one a window opens with, nor before the
 * page has a body: it has its address first.
 * @param {Page} target
 * @param {string} expression
 * @param {number} timeout
 */
export async function until(target, expression, timeout) {
  const loaded = `location.href !== 'about:blank' && document.body !== null && (${expression})`;
  const check = async () => ((await evaluate(target, loaded)) === true ? true : undefined);
  await poll(check, timeout, `${expression} was not true`);
}

/**
 * Evaluates `expression` in the page, awaits it if it is a promise, and returns its value as
 * JSON gives it. Throws if it throws, or if the page gives no answer within `timeout` ms. With
 * `userGesture`, it may do what a page may only do as the user clicks.
 * @param {Page} target
 * @param {string} expression
 * @param {number} [timeout]
 * @param {boolean} [userGesture]
 */
export async function evaluate(target, expression, timeout = 30_000, userGesture = false) {
  const params = { expression, awaitPromise: true, returnByValue: true, userGesture };
  return outcome(await command(target, 'Runtime.evaluate', params, timeout), expression);
}

/**
 * Sends the page the command `method` with `params`, and returns the first message `answers`
 * takes for its answer: by default, the reply to it. Throws if none comes within `timeout` ms.
 * Tries again once if it cannot reach the page: of thousands of connections, a browser refuses one.
 * @param {Page} target
 * @param {string} method
 * @param {Record<string, unknown>} params
 * @param {number} timeout
 * @param {(message: Reply) => boolean} [answers]
 */
export async function command(target, method, params, timeout, answers) {
  const send = async () => {
    const socket = new WebSocket(target.webSocketDebuggerUrl);
    try {
      return await ask(socket, method, params, timeout, answers);
    } finally {
      socket.close();
    }
  };
  try {
    return await send();
  } catch (error) {
    if (!(error instanceof Unsent)) throw error;
    await sleep(250);
    return await send();
  }
}

/**
 * Does what `command` does over `socket`, to the page's `webSocketDebuggerUrl`, as it opens, and
 * leaves it open: what some commands do lasts as long.
 * @param {WebSocket} socket
 * @param {string} method
 * @param {Record<string, unknown>} params
 * @param {number} timeout
 * @param {(message: Reply) => boolean} [answers]
 * @returns {Promise<Reply>}
 */
export async function ask(socket, method, params, timeout, answers = (it) => it.id === 1) {
  /** @type {NodeJS.Timeout | undefined} */
  let timer;
  try {
    return await new Promise((resolve, reject) => {
      /**
       * @param {string} why
       * @param {new (message: string) => Error} [Kind]
       */
      const fail = (why, Kind = Error) => {
        reject(new Kind(`${why}, sending ${method} ${JSON.stringify(params).slice(0, 80)}`));
      };
      const late = `no answer within ${String(timeout / 1000)} s`;
      timer = setTimeout(fail, timeout, late, Unanswered);
      socket.onopen = () => {
        // From here on, its close tells.
        socket.onerror = null;
        socket.send(JSON.stringify({ id: 1, method, params }));
      };
      socket.onerror = () => {
        fail(`cannot reach the page at ${socket.url}`, Unsent);
      };
      socket.onclose = () => {
        fail('the page went away');
      };
      socket.onmessage = (event) => {
        /** @type {unknown} */
        const parsed = JSON.parse(String(event.data));
        const message = /** @type {Reply} */ (parsed);
        if (answers(message)) {
          resolve(message);
        }
      };
    });
  } finally {
    clearTimeout(timer);
    socket.onclose = null;
  }
}

/**
 * Gives the page the key event `key`, as DevTools' `Input.dispatchKeyEvent` describes one.
 * @param {Page} target
 * @param {Record<string, unknown>} key
 */
export async function sendKey(target, key) {
  await command(target, 'Input.dispatchKeyEvent', key, 10_000);
}

/**
 * @param {Reply} reply
 * @param {string} expression
 */
function outcome({ error, result }, expression) {
  if (error || result?.exceptionDetails) {
    const why = error?.message ?? JSON.stringify(result?.exceptionDetails);
    throw new Error(`${expression.slice(0, 80)} failed: ${why}`);
  }
  return result?.result?.value;
}

/**
 * Crashes the process that runs the page, which answers with an event rather than a reply.
 * @param {Page} target
 */
export async function crash(target) {
  const crashed = (/** @type {Reply} */ it) => it.method === 'Inspector.targetCrashed';
  await command(target, 'Page.crash', {}, 10_000, crashed);
}

/**
 * Calls a command as the page's app does.
 * @param {Page} target
 * @param {string} command
 * @param {Record<string, unknown>} [args]
 */
export function call(target, command, args) {
  return evaluate(target, invoke(command, args));
}

/**
 * Has the page's app restore the workspace `name`. That closes the page, so it does it only once it has
 * answered.
 * @param {Page} target
 * @param {string} name
 */
export async function restoreWorkspace(target, name) {
  const args = JSON.stringify({ name });
  await evaluate(target, `void setTimeout(__QORDIA__.invoke, 0, 'restore_workspace', ${args})`);
}

/**
 * The window of the page's app.
 * @param {Page} target
 * @returns {Promise<WindowInfo>}
 */
export async function info(target) {
  return /** @type {WindowInfo} */ (await call(target, 'current_window'));
}

/**
 * The windows that the page's app may control.
 * @param {Page} target
 * @returns {Promise<WindowInfo[]>}
 */
export async function windows(target) {
  return /** @type {WindowInfo[]} */ (await call(target, 'list_windows'));
}

/**
 * The script that calls a command.
 * @param {string} command
 * @param {Record<string, unknown>} [args]
 */
export function invoke(command, args = {}) {
  return `__QORDIA__.invoke(${JSON.stringify(command)}, ${JSON.stringify(args)})`;
}
