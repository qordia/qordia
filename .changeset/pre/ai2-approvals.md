---
'@qordia/protocol': minor
'@qordia/platform': minor
'@qordia/sdk-fdc3': minor
'@qordia/node': minor
'@qordia/testing': minor
'@qordia/theme': minor
'@qordia/cli': minor
---

Agents may change things on the desk once its user agrees: open an app, share a context, raise an
intent, arrange windows, save or open a workspace, and show a notification. The desk asks in a window
of its own, which no app, module or program can answer, and anything but a yes is a no. A window that
an agent changed says so, and the tray lists what each agent did and stops it. Machine policy can
have reads ask too (`AgentApprovals`) and take "Allow until sign-out" away (`AgentStandingGrants`).
In tests, `createDesk` takes `approve`, which answers as the user would. See `docs/agents.md`.
