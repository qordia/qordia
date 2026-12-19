---
'@qordia/cli': patch
---

A runtime in the CLI's cache that holds a file its release did not list is fetched and checked
again, as one whose file changed size already was. The CLI checks a runtime's files by the same
rule as the launcher, in the runtime's own code.
