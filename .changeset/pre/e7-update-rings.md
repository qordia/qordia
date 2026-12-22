---
'@qordia/protocol': minor
'@qordia/cli': minor
---

Machine policy has two new settings: `UpdateRing` (`pilot` or `broad`), whether a computer takes
each version of Qordia as soon as it is released or once it has been out for a week, and
`UpdateMirrorUrl`, a folder of the computer's own that the launcher and the runtime fetch versions
and channels from in place of qordia.app and GitHub. The heartbeat names the channel and the ring
each installation updates in, and the admin service's fleet counts installations by them.
`@qordia/protocol`'s `Policy` and `FleetGroup` types have them, and `qordia validate` checks the
settings. See `docs/deploy.md`.
