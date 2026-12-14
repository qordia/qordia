// The sign-in page: signs the user in to the desk through the `qordia` plugin, or out, in the
// user's locale.

/**
 * The page's text in English, by name. The desk's strings may give each in the user's locale,
 * under `qordia.desk.` and its name, such as `qordia.desk.signIn`.
 */
const ENGLISH = {
  signIn: 'Sign in',
  signOut: 'Sign out',
  cancel: 'Cancel',
  continueInBrowser: 'Continue in your browser.',
  signedIn: 'You are signed in to the desk.',
  whySignedOut: 'Sign in to open your apps.',
  whyLocked: 'The desk is locked, as nobody has used it for a while.',
  whyExpired: 'Your session has ended.',
};

/** Why the user has to sign in, by the state of their session. */
const REASONS = /** @type {const} */ ({
  signedOut: 'whySignedOut',
  locked: 'whyLocked',
  expired: 'whyExpired',
});

/** @typedef {keyof typeof ENGLISH} Name */
/** @typedef {{ chain: string[], strings: Record<string, Record<string, unknown>> }} Given */

const heading = /** @type {HTMLHeadingElement} */ (document.querySelector('h1'));
const list = /** @type {HTMLUListElement} */ (document.querySelector('#choices'));
const note = /** @type {HTMLParagraphElement} */ (document.querySelector('#status'));

/** The desk's strings for the page, by locale, from the first of its chain to the last. */
let given = /** @type {Given} */ ({ chain: [], strings: {} });

/**
 * Calls a command of the `qordia` plugin.
 * @param {string} command
 * @param {Record<string, unknown>} [args]
 */
function invoke(command, args) {
  return window.__TAURI_INTERNALS__.invoke(`plugin:qordia|${command}`, args);
}

/** @param {unknown} error */
function describe(error) {
  return typeof error === 'object' && error !== null && 'message' in error
    ? String(error.message)
    : String(error);
}

/** @param {unknown} error */
function report(error) {
  note.textContent = describe(error);
}

/**
 * The text named `name`, from the first locale of the chain the desk's strings have it in, the
 * plural's `other` form for one with plurals, else in English.
 * @param {Name} name
 */
function text(name) {
  for (const locale of given.chain) {
    const message = given.strings[locale]?.[name];
    if (typeof message === 'string') return message;
    if (typeof message === 'object' && message !== null && 'other' in message) {
      return String(message.other);
    }
  }
  return ENGLISH[name];
}

/** Reads the desk's strings for the page, and names the locale they are in. */
async function readStrings() {
  given = /** @type {Given} */ (await invoke('get_strings'));
  const shown = given.chain.find((locale) => Object.keys(given.strings[locale] ?? {}).length > 0);
  document.documentElement.lang = shown ?? 'en';
  heading.textContent = text('signIn');
  document.title = text('signIn');
}

/**
 * Shows `choices`, the first with the keyboard if one before had it, and says `text`.
 * @param {HTMLLIElement[]} choices
 * @param {string} text
 */
function show(choices, text) {
  const focused = list.contains(document.activeElement);
  list.replaceChildren(...choices);
  if (focused) list.querySelector('button')?.focus();
  note.textContent = text;
}

/**
 * @param {string} text
 * @param {() => void} choose
 */
function choice(text, choose) {
  const button = document.createElement('button');
  button.textContent = text;
  button.addEventListener('click', choose);
  button.addEventListener('keydown', (event) => {
    // A key held down on the choice before, whose place this one takes with the keyboard.
    if (event.key === 'Enter' && event.repeat) event.preventDefault();
  });
  const item = document.createElement('li');
  item.append(button);
  return item;
}

/** Signs the user in, then shows what comes of it. */
async function signIn() {
  const cancel = choice(text('cancel'), () => {
    invoke('cancel_sign_in').catch(report);
  });
  show([cancel], text('continueInBrowser'));
  const problem = await invoke('sign_in').then(() => '', describe);
  await showSession(problem);
}

/**
 * Shows the way in to the desk, or that the user is in. The desk closes the page once they are.
 * @param {string} [problem] why the last sign-in failed, if it did
 */
async function showSession(problem) {
  const session = /** @type {'active' | keyof typeof REASONS | null} */ (
    await invoke('get_session')
  );
  // `null` is a desk nobody signs in to.
  if (session === 'active' || session === null) {
    show([], text('signedIn'));
    return;
  }
  const choices = [
    choice(text('signIn'), () => {
      signIn().catch(report);
    }),
  ];
  if (session !== 'signedOut') {
    const signOut = choice(text('signOut'), () => {
      invoke('sign_out').catch(report);
    });
    choices.push(signOut);
  }
  show(choices, problem || text(REASONS[session]));
}

// The page shows in English if the desk's strings cannot be read.
readStrings()
  .catch(() => undefined)
  .then(() => showSession())
  .catch(report);
