# 0014: Themes, settings and the desk's look

- Status: accepted
- Date: 2026-12-10
- Milestone: E5
- Changes: ADR 0001 (new crates `qordia-theme`, `qordia-strings` and `qordia-adapter-theme-wasm`),
  ADR 0009 (themes and string packages load as modules do; modules fill slots), ADR 0011
  (`LockedSettings`)

## Context

A bank puts its brand on the desktop its traders use: the name, the logo, the colours and the font,
on the runtime's own windows, on every first-party module and, if an app wants it, on the app. It
does so with configuration and an npm package, not with a fork or a build. Users switch between
light and dark, and some need high contrast or less motion, which the operating system already
knows about. IT may want to fix some choices. Modules have settings, which users need one place to
change, and keys, which must not clash.

## Decision

### A theme is data in the W3C design tokens format

Themes use the Design Tokens Community Group's Format 2025.10 and Resolver 2025.10, both final
Community Group reports since 28 October 2025. Tokens live in `*.tokens.json` files; a resolver
document (`*.resolver.json`) names them in sets and in one modifier, `mode`, whose contexts are
`light`, `dark` and, optionally, `high-contrast`. Designers export tokens from their tools, and
Style Dictionary reads them; it does not apply resolver documents yet, so Qordia applies them
itself.

A theme package holds `qordia-theme.json` (`schemas/theme.v1.json`): its id, version, `engine`
range, name, the product name the runtime shows, its resolver document, whether `color.accent`
follows the system's accent colour, the backdrop of module windows, and its assets (logo, app and
tray icons, splash, fonts, the notification sound) and strings. A package may hold only JSON,
images, fonts, sounds and text: any other file type, so any script or page, refuses it, as does a
`package.json` with `bin`, an install script or dependencies, or an `npm-shrinkwrap.json` or a
`node_modules` folder, whose packages npm would install. npm runs a package's scripts when it
installs it, so `qordia add theme` checks a package before installing it, installs it with
`--ignore-scripts`, and checks it again before the manifest names it. Every path in a theme stays
inside its folder. The runtime serves a theme's assets on a scheme of its own, `qordia-theme`, and
only the files its manifest names as assets, each with a fixed content type and a content security
policy that runs no script, so an SVG cannot run one either. No window may go to that scheme. Only
fonts are served to other origins, to any origin as a web font is, so a site a desk window visits
can read them too. Pages of an https origin load them from WebView2's
`http://qordia-theme.localhost`, a secure origin to it (tried on Windows 11 with WebView2 158); that
WebKit loads them from `qordia-theme://localhost` is not yet tried.

Supported from the format: `$value`, `$type` (its own, else the token it refers to, else its
group's, never guessed), `$description`, `$extensions`, `$deprecated`, groups with `$extends` and
`$root`, aliases `{group.token}`, every simple and composite type, and every colour space of the
Color module. JSON Pointer `$ref` inside a token's value is refused with a fix, to use an alias: the
format says both that tools may and that they must support it, and no token Qordia needs requires
it. References between resolver documents and token files are supported.

### One token contract

`schemas/theme-tokens.v1.json` is a JSON Schema of the resolved tokens a page receives, one
property per token Qordia defines, with its DTCG type, its CSS system colour under forced colours,
and the pairs whose contrast must meet WCAG 2.2 AA. Codegen makes from it the Rust table
`qordia-theme` checks against, the TypeScript types and everything in `@qordia/theme`. A token's
CSS variable is `--q-` and its path, with `.` as `-` and camelCase as kebab case
(`color.textMuted` is `--q-color-text-muted`); one Rust function makes the name, and two tokens
with one name refuse the theme. First-party code
uses only contract tokens. A theme fills every one in `light` and `dark`, and in `high-contrast`
if it has that context, and may add its own, which reach pages too. A contract token added in a
later runtime carries `x-since`, and a theme whose `engine` range starts before it gets the
default theme's value.

### `qordia-theme` resolves; nothing else does

The runtime needs the theme before any webview opens, for title bars, the tray and the splash, so
Rust owns resolution and TypeScript only reads what it resolved. `qordia-theme` is a pure domain
crate. It reads a package through its `ThemeSource` port, resolves it, checks it, and works out
contrast. `qordia theme validate` and the runtime run the same check, the CLI through the crate
compiled to WebAssembly.

The layers, lowest first: the default theme built into the runtime, the theme package the desk's
manifest names, the manifest's `theme.overrides`, the team's theme (see "Team defaults"). Each
layer's resolver is applied with the mode as its input, a later layer's token replaces an earlier
one whole and groups merge, and aliases resolve across the merged tree, so overriding
`color.brand` reaches every alias of it. Circular aliases and `$extends`, and a value of the wrong
type refuse the theme. So does a missing contract token, which the check finds in the theme
package resolved on its own, before the default theme is under it. Contrast below AA fails
`validate` but is only logged at run time, so a brand is not refused for one pair at 4.4:1. A desk
whose theme is refused starts with the default theme, tells the user once, as for a module left
out, and records `theme.rejected`.

The mode shown is `high-contrast` whenever the system asks for it; otherwise the user's choice of
`system`, `light` or `dark`, or the team's, or the desk's, with `system` following the system. In
`high-contrast`, every colour token of the contract is its forced colour (`Canvas`, `CanvasText`,
`Highlight` and so on); a theme's own colours keep theirs, as WebView2 forces the user's contrast
colours on every page anyway, and the runtime leaves title bars and the tray to the system. When
the system asks for less motion, every duration is 0 ms. When the theme follows the system's
accent, `color.accent` is that colour, or the first of its shades with a contrast of 4.5:1 on
`color.surface`, and the text on it black or white, whichever contrasts more; when no shade has
that contrast, the theme's accent stays. The accent is a layer just above the theme, so every
alias of it follows, and a `color.accent` in the manifest's overrides or the team's tokens wins.

Every walk of a token tree uses a bounded work-list, never recursion, within new limits on files,
bytes, tokens, nesting, alias chains, resolver entries, fonts and asset size.

### Where a theme comes from

`theme.source` takes what a module's `source` takes, except a folder URL: an npm package, found as
modules are; a folder beside the manifest; or a `.tgz`, by path or https URL, pinned by
`integrity`, which the module code fetches, checks and unpacks. So every theme is read from a
local folder, which the runtime first lists to refuse files of other types. A folder URL is not
allowed: it cannot be listed, and could change under a desk that pins everything else. Machine
policy judges a theme's origin as a module's (`AllowedModuleRegistries`,
`RequireModuleIntegrity`). String packages follow the same rules.

### Following the system

The `SystemAppearance` port says what the system asks for: dark or light, high contrast, its
accent colour, less motion and whether windows may show its backdrops. On Windows the adapter
reads WinRT's `UISettings` and `AccessibilitySettings`, which are safe to call, and backdrops need
Windows 11 22H2 with transparency effects on. The runtime polls them on its
500 ms tick, as it polls the monitors: a read takes about 30 µs, and their change events would need
callbacks on another thread to reach the runtime, for no faster change anyone sees. Tauri does not do this for us: it reports Light under any contrast theme, and it sets each
webview's `prefers-color-scheme` from its window's theme. So the runtime sets each window's theme to
the mode it shows, which also tells each page, then publishes `theme.changed`. The frame is one for
the whole desk, so the window port has `set_frame`, which the host applies to every window it has
and every window it builds after, the sign-in page's too, and not a frame for each window.

### Apps get variables, and nothing else

The preload gives an app's own pages one adopted stylesheet, `@layer qordia.theme { :root { … } }`,
of the resolved variables, and the theme's fonts as `FontFace`s under families of their own, the
theme's family then the theme's id (`Acme Sans (acme.brand)`), so an app's own faces of that family
never change. When the desk can serve the fonts, its tokens name each renamed family before the
theme's own, matched ignoring case as CSS matches them, in `ThemeState.tokens` as in the variables,
so where a face does not load, an installed font of the family still shows. It sets each variable as a property, and gives each
face its address as a string, so no value can end the rule or add one; `ThemeState.variables` holds them by the names `qordia-theme` gives them, so the preload
repeats none of its naming. It sets no other property, not even `color-scheme`, so an app
that ignores the variables looks as it did, and an app's own rules for a `--q-*` variable win over
the layer when they are in no layer. An adopted sheet comes after the page's own, so the layer it
names would beat the page's layers; a page that keeps such rules in layers names `qordia.theme`
first (`@layer qordia.theme, app;`). Values come with the preload when the window opens; then the
page watches `theme.changed`, and asks `get_theme` once, as the look may have changed since the
window opened, keeping an event over an older answer. An app with `theme.inject` `off` gets nothing
injected, so a font token it reads shows the theme's family only where that font is installed.

WebView2 keeps `prefers-color-scheme` per profile, and a desk's webviews share one, so the last
window's theme sets it for every page (tried on Windows 11 with WebView2 158). So every page, an
`off` app's too, sees the mode the desk shows; with the desk on `system`, the default, that is the
system's, as before. Once E6 gives each app a profile of its own, an `off` app can keep the
system's scheme whatever the desk shows.

`@qordia/platform` adds `theme` (get, onChange, setMode), `@qordia/react` adds `useTheme()`, and
`@qordia/theme` gives apps the default theme as CSS, a Tailwind v4 file of `@theme inline`
variables, and the contract's types and custom properties. Codegen makes all three from the
contract through `qordia-theme`. Its `engine` entry, for Node.js, is `qordia-theme` compiled to
WebAssembly, which the CLI checks themes with; the main entry stays free of it, so pages and
bundles that only name tokens never load it.

### The window's chrome

Title bars take `chrome.titleBar.*` through the window's caption, text and border colours, which
Windows 11 lets an app set; winsafe wraps that call safely, so `qordia-sys-windows` gains none.
Elsewhere the title bar is light or dark. A theme may put Mica or Acrylic behind module windows
and their title bars, from Windows 11 22H2 while its transparency effects are on and outside high
contrast. Those windows are built see-through, and their pages leave their background clear while
`ThemeState.backdrop` names one. App windows never get one, as their pages would show through. Nor does
the window of a module whose manifest says so, as the dock's does (ADR 0010).
The tray icon, the splash shown while the desk starts, the About box and the icon of system
notifications come from the theme's assets; the desk's own `platform.icon` still wins over the
theme's icons, and its windows show the theme's `appIcon` when it has none or it does not load.
The tray's icon follows the taskbar, light or dark, which Windows keeps apart from the apps' mode;
under high contrast the tray shows the windows' icon. Its tooltip stays the desk's name rather
than the theme's product name, as several desks may run side by side under one theme. A frameless
window with a themed title bar needs a second webview in the window, which Tauri keeps behind its
`unstable` feature, so custom title bars wait for E9's multi-webview work.

The splash and the About page are the runtime's own pages on the theme's scheme, under a policy
that runs no script and loads only the theme's images and fonts. Each takes the theme as the
stylesheet of a page without the desk's tokens, which follows the scheme the desk sets on its
windows, so the user's mode as well as the system's. The splash shows the theme's splash image,
else its logo and product name, from the start until the first layout shows a window or opens
none, or sign-in shows, for at most 10 s; a desk that opens on its sign-in page skips it, and it
does not come back in that run. The tray's About item opens the other page: the theme's logo and
product name, the desk's name, the runtime's version and the theme's. A desk with no theme shows
both in Qordia's default theme. Windows' toasts show the windows' icon as their app's logo, from a
PNG file the desk writes in its folder before its first toast; notify-rust cannot set that logo, so
on Windows the desk calls `tauri-winrt-notification`, which notify-rust uses, itself. Elsewhere
notifications keep the app's own icon.

`ThemeState.theme` gives pages the address of the theme's notification sound, which the
notification center plays. The runtime asks the host for it, as `WindowHost::theme_file_url`,
since only the host knows where it serves the theme's files, which differs by system; it never
builds an address itself. The logo comes the same way, already chosen for the look the desk
shows: the theme's logo for dark backgrounds in dark mode, and in high contrast when the system is
dark, so that no page decides it, and pages hear of a new one as of any new look. A module page
plays the sound with no gesture first (tried on Windows 11 with WebView2 158, from the theme's
scheme, with no autoplay switch). WebKit is not yet tried; it may want the theme's scheme to answer
range requests for media, which it does not yet.

### Settings, keys and slots

A setting's value is, lowest first: its declared default, the desk's, the team's, the user's. A
setting declares a `scope`: `user` values follow the user to other computers through the state
service, and `machine` values stay on this computer. The runtime declares its own settings the
same way, as module `qordia.desk` (`qordia.desk.themeMode`, `qordia.desk.locale`), an id no module
may take. Keys follow the same order: a command's own, the desk's `hotkeys`, the team's, the
user's. The higher layers' keys are given first, then the others in the desk's order, so a key two
commands want goes to the higher layer's, and every key left off is reported.

Machine policy's `LockedSettings` names settings, commands (for their keys) and prefixes such as
`qordia.dock.*` that users may not change. A locked setting keeps the desk's or the team's value;
the user's is kept but unused, and the SDK refuses to change it with `permission_denied`. Users
cannot choose a theme or change its tokens, only the mode, so a locked brand needs no setting.

`modules/settings` renders every module's settings from their declarations, with no code for any
one module, through the new permission `settings.manage`. A module may fill a slot: the sign-in
screen, the splash or the screen of an empty desk; the first in the desk's order wins, and the
default stays otherwise. First-party strings go through `@qordia/i18n`; a theme or a string
package may add to them or replace them ([below](#strings)).

### Strings

A string package holds `qordia-strings.json` (`schemas/strings.v1.json`: its id, version, `engine`
range, name and the folder of its strings) and, in that folder, one catalog per locale, named for
it, such as `fr.json` (`schemas/catalog.v1.json`). A theme may have such a folder too. The rules
for files are a theme's, so a string package holds no code either, and it loads as a theme does:
from a folder or a pinned `.tgz` that policy allows, recorded as `strings.loaded` or
`strings.rejected`. The manifest lists string packages under `strings`, in order.

A catalog's keys are a module's id, a `.` and a name of the module's, such as
`qordia.dock.position`, and each value is a text or a plural, by CLDR category (`zero`, `one`,
`two`, `few`, `many`, `other`). A module's own English strings are in its code, so a desk needs no
package to work. The desk's strings go, lowest first: the theme's, then each package's in the
manifest's order, a later one replacing an earlier one's text for the same key and locale.

The new domain crate `qordia-strings` owns locales, catalogs and their merging. The runtime owns
the locale: the user's setting `qordia.desk.locale`, whose values are `system`, English and each
locale the desk has strings for, so `settle` gives it those locales before the team's values are
checked. `system` is the locale the system shows, read once as the desk starts with `sys-locale`,
else English. A module's page asks `get_strings` for its own strings, for the locale and each more
general one, then English (`fr-CA`, `fr`, `en`; a system's `zh-Hans-CN` also tries `zh-CN` before
`zh`), before its module starts, so a module reads them without waiting. `@qordia/i18n` only fills
placeholders, picks plurals with `Intl.PluralRules` and gives a text's direction. A page takes its
strings as it starts, so when the locales pages were given change, every module's page loads again
where it is, rather than each page being told to redraw; the resolver's window hides first, as the
choices it was asked are cancelled. The runtime's own windows (the
tray, About, the sign-in page) look up their strings the same way; the desk's error messages, for
developers and the log, stay in English.

### Team defaults

Until E6's admin service, a desk's manifest may name a team file (`team`, a path or https URL, with
optional `integrity`) of settings, keys and theme tokens. It loads with the modules and the theme,
before the splash and sign-in. Nothing signs it, so policy lets it come only from a place that
`AllowedManifestUrls` allows by itself, unless the manifest pins it with `integrity`, which the
manifest's own admission then covers: a desk that opens only signed manifests uses only a pinned
file. A file that holds no code needs no more than that, whatever policy says of modules. Its
values and keys are checked as the desk's are, and its tokens go over the manifest's overrides;
whatever does not apply is left out and reported, and the rest kept. The audit records say whether
the file loaded; what in it does not apply is only logged and notified, like a module's settings
the desk gives wrongly. E6 replaces it with defaults chosen by role.

### The CLI

The CLI's theme commands check a theme with the runtime's own code, `qordia-theme` in WebAssembly
(`qordia-adapter-theme-wasm`), so they find what a desk would. `qordia add theme` checks a theme's
`.tgz` before npm installs anything, and installs it without its scripts. `qordia theme preview`
runs the first-party modules on `@qordia/testing` in the browser rather than on the runtime, so it
needs no runtime download. [Theming](../theming.md#the-theme-cli) describes each command.

## Consequences

- The brand is set once, in a package that cannot run code, and the same runtime shows any brand.
- One Rust crate owns tokens, so the runtime, the CLI and the generated CSS cannot disagree, and
  one owns strings and locales.
- `@qordia/ui-kit`'s variables are renamed to the contract's (`--q-surface` is now
  `--q-color-surface`).
- Custom title bars, and macOS's accent, contrast and motion settings, wait for E9; publishing team
  defaults waits for E6, and the branded installer for M8.
