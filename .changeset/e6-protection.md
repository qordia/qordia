---
'@qordia/protocol': minor
---

An app's `protection` in the desk manifest blocks screenshots and recordings of its windows, printing,
and downloads. Machine policy can block them for every app and module with `DataProtectionCapture`,
`DataProtectionPrint` and `DataProtectionDownload`. A window that the system cannot keep out of
screenshots is recorded as `window.unprotected` in the audit log.
