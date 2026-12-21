---
'@qordia/cli': minor
---

`qordia verify <files...>` checks that Qordia's Release workflow built each file, such as an MSI or
one of Qordia's npm packages, on GitHub's runners, as its provenance attestation, signed through
Sigstore, says, and lists the SBOMs that describe it. It asks GitHub for the attestations, with the
token in `GH_TOKEN` or `GITHUB_TOKEN` if one is set, or reads them from a release's
`attestations.jsonl` with `--bundle`; `--source-ref` names the tag they must be built from.
