# @qordia/i18n

Strings in the user's locale, for Qordia modules and apps. `createStrings` looks each string up
along a chain of locales, such as `fr-CA`, `fr`, `en`, fills its `{placeholders}`, picks its plural
form with `Intl.PluralRules` and gives the direction its script runs in. A module gets its strings
as `ctx.strings`, the desk's over its own. See [docs/modules.md](../../docs/modules.md#its-strings).
