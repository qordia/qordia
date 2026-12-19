---
'@qordia/protocol': minor
---

`protection.clipboard` of an app in the desk manifest says where its user may paste what they copy in
its windows: anywhere, in the desk, in the app, or nowhere. Machine policy can limit every app and
module with `DataProtectionClipboard`. The protocol has `KeptCopy`, a copy that stays in the desk.
