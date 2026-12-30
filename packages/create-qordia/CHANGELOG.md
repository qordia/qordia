# create-qordia

## 0.1.0

### Minor Changes

- 1eb223a: Make and run a desk with Node.js alone: `npx create-qordia` writes a desk with two apps linked over
  FDC3, in React, Vue, Svelte or plain JavaScript, and `qordia dev` opens it with each app on a Vite
  dev server. `qordia run` opens a desk as its users see it, and `qordia add extension <name>
  --node | --rust | --dotnet` adds a program the desk starts, from a template.
  
  The CLI runs the signed Qordia runtime: from its cache, from the npm package of this computer's
  platform, or downloaded from the release or the mirror `QORDIA_RUNTIME_MIRROR` names, through the
  computer's proxy. It checks the release's signature, its version and every file's hash before it
  keeps or runs it. A desk names its runtime in the manifest's new `runtime.version`. See
  docs/cli.md.
  
  `qordia add app` and `qordia add module` add a web app or a web module from the templates.
  `qordia validate` checks a manifest, and the manifests of the modules in the desk's folders, as the
  runtime does, and with `--policy` a file of machine policy; each problem names its file, line,
  fix and docs. `qordia package` writes a desk for a web server, with the link and shortcuts that
  open it, and `--installer` an installer of the desk with its runtime, in the desk's name and icon.
  `qordia doctor` checks what desks need on a computer, and says which proxy and certificate
  authorities downloads use. `qordia diagnostics` writes a desk's diagnostics with its runtime.
  `qordia storage serve` runs the storage service a desk installs, and `qordia storage test` runs the
  Storage Protocol tests against any service.
  
  `qordia add theme` now changes only the manifest's `theme`, and keeps the rest as it is written.

### Patch Changes

- 3fca3e1: The packages have keywords on npm, and link to their pages on qordia.app. The docs have a page on
  micro-frontends, which `qordia mcp` serves too.
- 296192d: Each package has a README, and the docs that `qordia mcp` serves have two new guides: saving layouts
  and state, and running your own server. The skill in new desks says how an app keeps state.
- Updated dependencies [63f70b0]
- Updated dependencies [63f70b0]
- Updated dependencies [6439edf]
- Updated dependencies [16539ab]
- Updated dependencies [7c4f5b8]
- Updated dependencies [f5f364e]
- Updated dependencies [63f70b0]
- Updated dependencies [d71cdd2]
- Updated dependencies [3fca3e1]
- Updated dependencies [022a552]
- Updated dependencies [5f62cd1]
- Updated dependencies [b260c5b]
- Updated dependencies [022a552]
- Updated dependencies [022a552]
- Updated dependencies [b260c5b]
- Updated dependencies [b260c5b]
- Updated dependencies [6265f9f]
- Updated dependencies [2676b7c]
- Updated dependencies [be56eee]
- Updated dependencies [f972fe4]
- Updated dependencies [b260c5b]
- Updated dependencies [f3267d1]
- Updated dependencies [83d9856]
- Updated dependencies [83d9856]
- Updated dependencies [3f8581a]
- Updated dependencies [540c9da]
- Updated dependencies [540c9da]
- Updated dependencies [ccf8993]
- Updated dependencies [70eed3f]
- Updated dependencies [30eeedb]
- Updated dependencies [ebcd87a]
- Updated dependencies [c1b6d6c]
- Updated dependencies [55840fa]
- Updated dependencies [1538de0]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [534e734]
- Updated dependencies [534e734]
- Updated dependencies [e413f06]
- Updated dependencies [e413f06]
- Updated dependencies [e413f06]
- Updated dependencies [e413f06]
- Updated dependencies [e4c2b08]
- Updated dependencies [e4c2b08]
- Updated dependencies [e4c2b08]
- Updated dependencies [e4c2b08]
- Updated dependencies [e4c2b08]
- Updated dependencies [e4c2b08]
- Updated dependencies [e4c2b08]
- Updated dependencies [e4c2b08]
- Updated dependencies [5bdc3e3]
- Updated dependencies [f622510]
- Updated dependencies [f622510]
- Updated dependencies [f622510]
- Updated dependencies [1eb223a]
- Updated dependencies [7dabeb5]
- Updated dependencies [7dabeb5]
- Updated dependencies [7dabeb5]
- Updated dependencies [7dabeb5]
- Updated dependencies [95cf0f2]
- Updated dependencies [296192d]
  - @qordia/cli@0.1.0

## 0.1.0-rc.3

### Patch Changes

- 296192d: Each package has a README, and the docs that `qordia mcp` serves have two new guides: saving layouts
  and state, and running your own server. The skill in new desks says how an app keeps state.
- Updated dependencies [83d9856]
- Updated dependencies [83d9856]
- Updated dependencies [3f8581a]
- Updated dependencies [540c9da]
- Updated dependencies [540c9da]
- Updated dependencies [ccf8993]
- Updated dependencies [316af6f]
- Updated dependencies [30eeedb]
- Updated dependencies [5bdc3e3]
- Updated dependencies [95cf0f2]
- Updated dependencies [296192d]
  - @qordia/cli@0.1.0-rc.3

## 0.1.0-rc.2

### Patch Changes

- Updated dependencies
  - @qordia/cli@0.1.0-rc.2

## 0.1.0-rc.1

### Patch Changes

- Updated dependencies [f3267d1]
- Updated dependencies [e413f06]
- Updated dependencies [e413f06]
- Updated dependencies [e413f06]
- Updated dependencies [e413f06]
  - @qordia/cli@0.1.0-rc.1

## 0.1.0-rc.0

### Minor Changes

- 1eb223a: Make and run a desk with Node.js alone: `npx create-qordia` writes a desk with two apps linked over
  FDC3, in React, Vue, Svelte or plain JavaScript, and `qordia dev` opens it with each app on a Vite
  dev server. `qordia run` opens a desk as its users see it, and `qordia add extension <name>
  --node | --rust | --dotnet` adds a program the desk starts, from a template.
  
  The CLI runs the signed Qordia runtime: from its cache, from the npm package of this computer's
  platform, or downloaded from the release or the mirror `QORDIA_RUNTIME_MIRROR` names, through the
  computer's proxy. It checks the release's signature, its version and every file's hash before it
  keeps or runs it. A desk names its runtime in the manifest's new `runtime.version`. See
  docs/cli.md.
  
  `qordia add app` and `qordia add module` add a web app or a web module from the templates.
  `qordia validate` checks a manifest, and the manifests of the modules in the desk's folders, as the
  runtime does, and with `--policy` a file of machine policy; each problem names its file, line,
  fix and docs. `qordia package` writes a desk for a web server, with the link and shortcuts that
  open it, and `--installer` an installer of the desk with its runtime, in the desk's name and icon.
  `qordia doctor` checks what desks need on a computer, and says which proxy and certificate
  authorities downloads use. `qordia diagnostics` writes a desk's diagnostics with its runtime.
  `qordia storage serve` runs the storage service a desk installs, and `qordia storage test` runs the
  Storage Protocol tests against any service.
  
  `qordia add theme` now changes only the manifest's `theme`, and keeps the rest as it is written.

### Patch Changes

- Updated dependencies [ebcd87a]
- Updated dependencies [c1b6d6c]
- Updated dependencies [55840fa]
- Updated dependencies [1538de0]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [534e734]
- Updated dependencies [534e734]
- Updated dependencies [e4c2b08]
- Updated dependencies [e4c2b08]
- Updated dependencies [e4c2b08]
- Updated dependencies [e4c2b08]
- Updated dependencies [e4c2b08]
- Updated dependencies [e4c2b08]
- Updated dependencies [e4c2b08]
- Updated dependencies [e4c2b08]
- Updated dependencies [f622510]
- Updated dependencies [f622510]
- Updated dependencies [f622510]
- Updated dependencies [1eb223a]
- Updated dependencies [7dabeb5]
- Updated dependencies [7dabeb5]
- Updated dependencies [7dabeb5]
- Updated dependencies [7dabeb5]
- Updated dependencies [7dabeb5]
- Updated dependencies [ca361c0]
  - @qordia/cli@0.1.0-rc.0
