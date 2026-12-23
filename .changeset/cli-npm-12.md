---
'@qordia/cli': patch
---

`qordia theme validate`, `qordia theme preview` and `qordia add theme` work with npm 12, which
prints the JSON of `npm pack` and `npm view` in another shape.
