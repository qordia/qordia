---
'@qordia/protocol': minor
'@qordia/cli': minor
---

A runtime release's statement may list the earlier versions it withdraws (`withdrawn` in
`RuntimeRelease`), as a hole is known in them. The CLI refuses a statement that withdraws a version
that is not earlier than its own.
