---
'@qordia/launcher': minor
'@qordia/testing': minor
'@qordia/cli': minor
---

The launcher saves the desk's windows as a workspace, under a name the user types, and deletes the
user's own. Its setting `searchWorkspaces` turns this off too. With no window open, saving a workspace
now fails with `conflict`, where it stored one that closed every window once opened.
