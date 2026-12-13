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

- a file that is not JSON, an image, a font, a sound or text, such as any `.js`, or a `package.json`
  with `bin` or an install script;
- a token that does not resolve, or a token of Qordia's theme contract that is missing or of the
  wrong type, in light, dark, or high contrast when the theme has that mode;
- text whose contrast is below WCAG 2.2 AA. A desk shows such a theme and only logs it; the CLI
  fails it.

A file that is not data stops the check there, as it stops the runtime loading the theme.
