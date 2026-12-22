# @qordia/node

## 0.1.0-rc.1

### Patch Changes

- Updated dependencies [e413f06]
  - @qordia/protocol@0.1.0-rc.1
  - @qordia/platform@0.1.0-rc.1
  - @qordia/sdk-fdc3@0.1.0-rc.1

## 0.1.0-rc.0

### Minor Changes

- f622510: `@qordia/node`, a Node.js program's place on a running desk: `connect({ appId })` finds the desk and
  joins it as one of its apps of `type` `other`, and gives the program standard FDC3 3.0, the desk's
  state and the user's tokens, with the platform SDK's `QordiaError`. It joins the desk again after a
  drop, with its channels and listeners. See `docs/node.md`.
  
  `QordiaMessaging.resubscribe()` subscribes the FDC3 proxy's listeners again over a new connection
  to the desktop agent, and `EXCHANGE_TIMEOUT_MS` is how long a request waits for its answer.

### Patch Changes

- Updated dependencies [c1b6d6c]
- Updated dependencies [ea2e01d]
- Updated dependencies [ea2e01d]
- Updated dependencies [ea2e01d]
- Updated dependencies [55840fa]
- Updated dependencies [55840fa]
- Updated dependencies [8866f99]
- Updated dependencies [1538de0]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [ebcd87a]
- Updated dependencies [534e734]
- Updated dependencies [534e734]
- Updated dependencies [534e734]
- Updated dependencies [534e734]
- Updated dependencies [534e734]
- Updated dependencies [534e734]
- Updated dependencies [534e734]
- Updated dependencies [534e734]
- Updated dependencies [534e734]
- Updated dependencies [e4c2b08]
- Updated dependencies [e4c2b08]
- Updated dependencies [e4c2b08]
- Updated dependencies [e4c2b08]
- Updated dependencies [ce2b89d]
- Updated dependencies [2ee7bdb]
- Updated dependencies [e6a1574]
- Updated dependencies [1b11dcb]
- Updated dependencies [1b11dcb]
- Updated dependencies [8ffb62a]
- Updated dependencies [454016f]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [f622510]
- Updated dependencies [f622510]
- Updated dependencies [f622510]
- Updated dependencies [f622510]
- Updated dependencies [f622510]
- Updated dependencies [f622510]
- Updated dependencies [1eb223a]
- Updated dependencies [7dabeb5]
- Updated dependencies [7dabeb5]
- Updated dependencies [7dabeb5]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
- Updated dependencies [612fc82]
  - @qordia/sdk-fdc3@0.1.0-rc.0
  - @qordia/platform@0.1.0-rc.0
  - @qordia/protocol@0.1.0-rc.0
