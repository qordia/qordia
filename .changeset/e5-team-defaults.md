---
'@qordia/protocol': minor
---

A desk's manifest may name its team's defaults, `team: { source, integrity }`: a file
(`schemas/team.v1.json`) of values for settings, keys for commands and tokens over the theme, each
over the desk's own; a user's value of a setting still goes over the team's. Machine policy lets the file come only from a place
`AllowedManifestUrls` allows, unless the manifest pins it. The audit records `team.loaded` and
`team.rejected` say whether it loaded, and `ThemeState.choice` is the team's mode when the user
has picked none.
