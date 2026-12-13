# Theming

A desk's look comes from a theme package: design tokens, images, fonts and sounds, with no code.
A desk's manifest names its theme ([manifest](manifest.md#theme)), and a desk without one has
Qordia's default theme.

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

- a file that is not JSON, an image, a font, a sound or text, such as any `.js`; a `package.json`
  with `bin`, an install script or dependencies; or an `npm-shrinkwrap.json` or a `node_modules`
  folder, whose packages npm would install;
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

The gallery shows each of Qordia's own modules in light, dark and high contrast: the dock along an
edge and along the top, the launcher, notifications and their history, the intent resolver asking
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
