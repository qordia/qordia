# @qordia/react

## 0.1.0

### Minor Changes

- c1b6d6c: `window.fdc3` is FDC3 3.0. "Coming from FDC3 2.x" in docs/fdc3.md lists what that removes, changes and
  adds.
  
  In `@qordia/react`, `useFdc3Context` now returns `{ context, metadata }`, and `useClearContext` is new.
  
  An app in the desk manifest may have an `fdc3Version`.
  
  Every package needs Node.js 22 or later.
- ebcd87a: `theme` gives the desk's look: `get()`, `onChange(handler)` for each new look, and `setMode(mode)`
  for the user's mode, which rejects with `permission_denied` when machine policy locks it. Modules
  have it as `ctx.theme`, and React as `useTheme()`. The platform also exports `ThemeState`,
  `ThemeMode` and `ModeChoice`. A test desk's `setSystemLook({ dark, highContrast, reducedMotion })`
  says what its system asks for, and every page hears of the look that follows.
- 1b11dcb: `@qordia/platform` opens, moves, resizes, focuses, closes and lists windows (`windows`), follows
  what happens to them (`windows.onEvent` and `events`), and reads the app's manifest entry
  (`app.getManifest`). Every failure is a `QordiaError` with a `code` to act on.
  
  `@qordia/react` has `useFdc3Context`, `useIntentListener`, `useUserChannel` and `useWindow`.
  
  `desk.connect(appId)` in `@qordia/testing` now returns the app's platform API with its
  `DesktopAgent` as `fdc3`, instead of the `DesktopAgent` alone, as does `onLaunch`. Its `install()`
  makes the test's page that app's, for testing components.
  
  `@qordia/protocol` no longer exports `invoke` and `channel`. Pages reach the runtime through the
  `connection` the runtime gives them, so apps bundle no Tauri code.

### Patch Changes

- 3fca3e1: The packages have keywords on npm, and link to their pages on qordia.app. The docs have a page on
  micro-frontends, which `qordia mcp` serves too.
- Updated dependencies [7c4f5b8]
- Updated dependencies [63f70b0]
- Updated dependencies [3fca3e1]
- Updated dependencies [022a552]
- Updated dependencies [022a552]
- Updated dependencies [b260c5b]
- Updated dependencies [b260c5b]
- Updated dependencies [2676b7c]
- Updated dependencies [b260c5b]
- Updated dependencies [83d9856]
- Updated dependencies [3f8581a]
- Updated dependencies [540c9da]
- Updated dependencies [ccf8993]
- Updated dependencies [70eed3f]
- Updated dependencies [c1b6d6c]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [534e734]
- Updated dependencies [1b11dcb]
- Updated dependencies [8ffb62a]
- Updated dependencies [454016f]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [f622510]
  - @qordia/platform@0.1.0

## 0.1.0-rc.2

### Patch Changes

- Updated dependencies [83d9856]
- Updated dependencies [3f8581a]
- Updated dependencies [540c9da]
- Updated dependencies [ccf8993]
- Updated dependencies [beb596d]
  - @qordia/platform@0.1.0-rc.2

## 0.1.0-rc.1

### Patch Changes

- @qordia/platform@0.1.0-rc.1

## 0.1.0-rc.0

### Minor Changes

- c1b6d6c: `window.fdc3` is FDC3 3.0. "Coming from FDC3 2.x" in docs/fdc3.md lists what that removes, changes and
  adds.
  
  In `@qordia/react`, `useFdc3Context` now returns `{ context, metadata }`, and `useClearContext` is new.
  
  An app in the desk manifest may have an `fdc3Version`.
  
  Every package needs Node.js 22 or later.
- ebcd87a: `theme` gives the desk's look: `get()`, `onChange(handler)` for each new look, and `setMode(mode)`
  for the user's mode, which rejects with `permission_denied` when machine policy locks it. Modules
  have it as `ctx.theme`, and React as `useTheme()`. The platform also exports `ThemeState`,
  `ThemeMode` and `ModeChoice`. A test desk's `setSystemLook({ dark, highContrast, reducedMotion })`
  says what its system asks for, and every page hears of the look that follows.
- 1b11dcb: `@qordia/platform` opens, moves, resizes, focuses, closes and lists windows (`windows`), follows
  what happens to them (`windows.onEvent` and `events`), and reads the app's manifest entry
  (`app.getManifest`). Every failure is a `QordiaError` with a `code` to act on.
  
  `@qordia/react` has `useFdc3Context`, `useIntentListener`, `useUserChannel` and `useWindow`.
  
  `desk.connect(appId)` in `@qordia/testing` now returns the app's platform API with its
  `DesktopAgent` as `fdc3`, instead of the `DesktopAgent` alone, as does `onLaunch`. Its `install()`
  makes the test's page that app's, for testing components.
  
  `@qordia/protocol` no longer exports `invoke` and `channel`. Pages reach the runtime through the
  `connection` the runtime gives them, so apps bundle no Tauri code.

### Patch Changes

- Updated dependencies [c1b6d6c]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [534e734]
- Updated dependencies [1b11dcb]
- Updated dependencies [8ffb62a]
- Updated dependencies [454016f]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [f622510]
  - @qordia/platform@0.1.0-rc.0
