---
'@qordia/sdk-fdc3': minor
---

A themed page gets the theme's fonts: each as a font face under a family of its own, the theme's
family then the theme's id, such as `Acme Sans (acme.brand)`, which the desk's font tokens and
their `--q-*` custom properties name before the theme's family. An app's own faces of the theme's
family never change. An app whose manifest entry sets `theme.inject` to `off` gets none.
