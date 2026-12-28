# Theming

A desk's look comes from a theme package: design tokens, images, fonts and sounds, with no code.
A desk's manifest names its theme ([manifest](manifest.md#theme)), and a desk without one has
Qordia's default theme.

## A theme package

A theme is a folder of data, published as an npm package or kept beside the desk's manifest.
`qordia theme new` writes one to start from (see [Starting a theme](#starting-a-theme)).

```text
acme-theme/
├── qordia-theme.json         the theme: its id, names, options and assets
├── default.resolver.json     which token files make each mode
├── tokens/
│   ├── base.tokens.json      tokens every mode shares: space, radius, font, motion
│   ├── light.tokens.json     colours, title bar and elevation in light
│   └── dark.tokens.json      the same in dark
├── logo.svg                  each asset qordia-theme.json names
└── package.json              to publish it on npm
```

```json
{
  "$schema": "https://qordia.app/schemas/theme.v1.json",
  "id": "acme.brand",
  "version": "1.0.0",
  "engine": "^0.5.0",
  "name": "Acme",
  "productName": "Acme Desk",
  "tokens": "default.resolver.json",
  "accent": "theme",
  "chrome": { "backdrop": "mica" },
  "assets": {
    "logo": "logo.svg",
    "logoDark": "logo-dark.svg",
    "appIcon": "icon.png",
    "trayIcon": "tray.png",
    "trayIconDark": "tray-dark.png",
    "splash": "splash.png",
    "fonts": [{ "family": "Acme Sans", "src": "fonts/acme-sans.woff2", "weight": "400 700" }],
    "sounds": { "notification": "sounds/new.ogg" }
  },
  "strings": "strings"
}
```

- `engine`: the versions of the runtime the theme works with, as a semantic versioning range.
- `productName`: what the runtime calls itself in the About box and on the splash. The tray's
  tooltip stays the desk's name, as several desks may run under one theme.
- `tokens`: the theme's resolver document.
- `accent`: `theme`, the default, keeps the theme's `color.accent`; `system` takes the system's
  accent colour, or the first of its shades with a contrast of 4.5:1 on `color.surface`.
- `chrome.backdrop`: `none`, the default, colours title bars from the `chrome.titleBar` tokens;
  `mica` and `acrylic` show Windows 11's backdrops behind module windows, but for one whose module says
  `"backdrop": false`, as the dock does, which is in the theme's own colours. The title bar of a window
  that an [agent](agents.md#see-and-stop-an-agent) changed takes the `chrome.agent` tokens.
- `assets`: the logo, on the splash, the About box and the settings page, and `logoDark` on dark
  backgrounds; the PNG icon of the desk's windows, taskbar buttons and system notifications; the
  tray's icon for a light and a dark taskbar, by default the app icon; the image the splash shows
  while the desk starts; the fonts the tokens name; and the sound of a new notification.
- `strings`: a folder of strings by locale, as a [string package](manifest.md#strings) holds.

The [schema](../schemas/theme.v1.json) says what each field takes.

### Tokens and modes

Tokens use the W3C design tokens format 2025.10, so designers can export them from their tools.
The resolver document (Resolver 2025.10) names the token files of each context of its modifier
`mode`: `light`, `dark`, and `high-contrast` if the theme has it. A theme fills every token of
Qordia's token contract, [`schemas/theme-tokens.v1.json`](../schemas/theme-tokens.v1.json), in each
mode it has, and may add tokens of its own. Qordia's default theme, which `theme new` copies, fills
every one. Each token reaches pages as a CSS custom property: `--q-` and its path, with `.` as `-`
and camel case as kebab case, so `color.textMuted` is `--q-color-text-muted`.

The tokens a desk shows come from these layers, lowest first: Qordia's default theme, the theme
package, the manifest's [`theme.overrides`](manifest.md#theme), then the team's tokens
([team defaults](manifest.md#team-defaults)), those for everyone and then those for the user's
roles. A later layer's token replaces an earlier one, and aliases resolve after, so overriding
`color.brand` reaches every alias of it.

### Modes and the system

The mode a desk shows, who picks it, and what of the system it follows, live, are in
[the platform API](platform.md#the-desks-look). In high contrast every colour of the contract is
the system's contrast colour (`Canvas`, `CanvasText`, `Highlight` and so on), title bars are the
system's, and the tray shows the windows' icon. On macOS, "Increase contrast" shows high contrast in
the theme's own colours, as macOS forces none on pages: its `high-contrast` context, else its light
or dark tokens, as the user's mode picks them. A page that has the theme only as a stylesheet keeps
its colours. `qordia theme check` checks the contrast of a theme's `high-contrast` context, and the
preview shows high contrast as Windows does.

### What a desk refuses

A theme holds only data: JSON, images, fonts, sounds and text. Any other file, such as a script or a
page, refuses it. So do a `package.json` with `bin`, an install script or dependencies, and an
`npm-shrinkwrap.json` or a `node_modules` folder, whose packages npm would install. A desk whose
theme is refused, does not resolve in every mode, or needs another runtime shows the default theme
and says why ([manifest](manifest.md#theme)).

### In apps and modules

An app's own pages get every token as a variable, in the cascade layer `qordia.theme`, so the app's
own rules for them win, and nothing else: no reset and no colour scheme, so a page that uses none of
them looks as before. An app with [`theme.inject`](manifest.md#apps) `off` gets none. For script,
`theme` in `@qordia/platform` gives the tokens and the look, and `useTheme()` in React
([platform](platform.md#the-desks-look)). For pages outside the desk, `@qordia/theme` gives the
default theme as CSS, Tailwind v4 utilities over it, and each token's property name. Modules get
the same, with the look and controls of `@qordia/ui-kit` ([modules](modules.md#its-look)).

### On the runtime

In this repository, `pnpm test:theme` checks a theme on the real runtime, on Windows. It runs one
desk in the default theme, then with a brand theme in its manifest, with nothing rebuilt between.
Every module page, app page and title bar must take the theme's colours, and the splash its image
and product name. A change of the user's mode must reach every page with none loaded again. The
page of an app with `inject` `off` must match its capture under the default theme, pixel for pixel.
A theme that holds a script must be left out.

## Customising a desk

A desk is customised with its manifest and npm packages, without code:

- each module's settings, shown on the settings page, set by the desk, the team or the user
  ([modules](modules.md#settings), [platform](platform.md#the-desks-settings));
- the team's defaults for settings, keys and theme tokens ([manifest](manifest.md#team-defaults));
- keys for commands, which the user may change on the settings page
  ([platform](platform.md#the-desks-settings));
- modules in place of the sign-in page, the splash and the empty workspace
  ([modules](modules.md#slots));
- strings in the user's language, from the theme and string packages
  ([manifest](manifest.md#strings), [modules](modules.md#its-strings));
- machine policy's locks on any of them ([policy](policy.md#locked-settings)).

## The theme CLI

The `qordia` CLI (`@qordia/cli`) checks a theme with Qordia's own theme engine, the code the
runtime runs, so it finds what a desk would. It needs only Node.js.

### Starting a theme

```sh
npx @qordia/cli theme new acme-theme
```

`qordia theme new <folder>` writes Qordia's default theme into the folder, which must be new or
empty, with the id and the name of the folder's name (`acme-theme`). Change the tokens in
`tokens/`. A desk uses the folder as it is, with
`"theme": { "source": "./acme-theme" }`. To publish the theme on npm, add a `package.json`.

### Checking a theme

```sh
npx @qordia/cli theme validate ./acme-theme
```

`qordia theme validate [<folder>]` checks the theme in the folder, by default the current one, and
exits with 1 if it does not pass. It reads the folder as the runtime does: it lists every file below
it, a link as a file, and reads only the files the theme names. A folder with a `package.json` is
checked as npm would install it, with only the files `npm pack` would publish, so a git checkout of
a theme package checks as its published package. It prints each problem with its fix:

- anything a desk refuses in a theme ([What a desk refuses](#what-a-desk-refuses)), such as any
  `.js`;
- a token that does not resolve, or a token of Qordia's theme contract that is missing or of the
  wrong type, in light, dark, or high contrast when the theme has that mode;
- text whose contrast is below WCAG 2.2 AA. A desk shows such a theme and only logs it; the CLI
  fails it.

A file that is not data stops the check there, as it stops the runtime loading the theme.

### Previewing a theme

```sh
npx @qordia/cli theme preview ./acme-theme
```

`qordia theme preview [<folder>] [--port <port>] [--no-open]` checks the theme as `theme validate`
does, then serves a gallery of it at `http://127.0.0.1:<port>/` and opens it in the browser. The
port is a free one unless `--port` names one, and with `--no-open` the command only prints the
address. A theme with errors, which a desk would not load, is not served, and the command exits
with 1; a theme with only warnings is served after them. The gallery serves until Ctrl+C stops it,
and only to this computer: its own few pages, asked for by its own address.

The gallery shows each of Qordia's own modules in light, dark and high contrast: the dock floating
and along a side, the launcher, notifications and their history, the intent resolver asking
which app to use, the settings with another module's settings and one locked by machine policy,
and the inspector. Each runs its own code on a test desk in the browser (`@qordia/testing`, the
runtime compiled to WebAssembly), in the theme's tokens for that mode. High contrast takes the
system colours the browser gives, and a theme whose accent comes from the system shows its own.

It does not show what a desk loads from the theme's files: its fonts, logo, icons, sounds, splash
and window backdrop. Nor does it show the runtime's own windows (splash, sign-in, about), their
title bars or the tray icon. A desk run with the theme shows them all.

### Adding a theme from npm

```sh
npx @qordia/cli add theme @acme/qordia-theme@1.2.0
```

`qordia add theme <package> [--manifest <qordia.json>]` adds a theme from npm to the desk whose
manifest it names, by default `qordia.json` in the current folder. It asks npm's registry, with the
desk's npm settings, which one version `<package>` names, has npm pack that version, and checks the
`.tgz` as the runtime checks a theme pinned to one: it must be the one the registry lists, hold only
files and folders, each once, and nothing after the end of its archive, and name that version in its
`package.json`. The check is the one `theme validate` makes, and it covers what the registry says of
the package's commands, scripts and dependencies too, which npm installs by. A package the check
refuses changes nothing, and the command exits with 1.

Otherwise npm installs the version checked, with `npm install --save --save-prod --save-exact
--ignore-scripts`, which beat the desk's npm settings, in the folder where it keeps the desk's
packages: the manifest's folder or the nearest one above it with a `package.json` or a
`node_modules`, which the command names. The command checks the theme there again, then sets
`theme.source` to the package's name. If that check fails, the manifest is not changed, and the
command says what npm installed and how to remove it; a desk whose manifest already names the
package shows Qordia's default theme until then. The command prints any warning, such as low
contrast, which the runtime only logs. It keeps the rest of `theme`, such as `mode` and `overrides`,
and removes `integrity`. A computer whose machine policy sets
[`RequireModuleIntegrity`](policy.md#modules) shows only a pinned theme, so the command says when it
removes one, and it says when a signed manifest must be signed again.

`<package>` is the package's name, with a version or a tag after `@` if any, not a path or a URL.
The command installs nothing when npm would keep the theme where the desk does not look for it, such
as at the root of a drive, or on Windows for any desk in a network folder, a `\\server\share` path,
since npm runs there through `cmd.exe`, which cannot work in one; when npm would add, change or
remove any other package there, such as one no `package.json` lists, or all of a desk not installed
yet: run `npm install` first; when npm does not print what it would install; or when pnpm or yarn
keeps the desk's packages: install the theme with that tool, check it with `qordia theme validate`,
and name it in `theme.source`. The check does not cover whether the theme's `engine` takes the
desk's runtime, nor whether the manifest's `overrides` resolve over it.
