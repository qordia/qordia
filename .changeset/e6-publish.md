---
'@qordia/platform': minor
'@qordia/module': minor
'@qordia/protocol': minor
---

`workspaces.publish(name, { role })` gives the team a copy of one of the user's own workspaces, for everyone
or for one role, and `unpublish` takes it back. Both need the new permission `workspaces.publish`, and
the user one of the roles in the manifest's `auth.roles.admins`. The audit event
`workspace.published` is now recorded, with the role.
