# Deploy with Intune, Configuration Manager, Group Policy or Jamf

How to put Qordia's MSIs and machine policy on your computers with the tools you already use.
[Install Qordia](deploy.md) says what the MSIs install and the properties they take, and
[machine policy](policy.md) what each setting does.

## What to download

From 0.1.0-rc.1, each [release](https://github.com/qordia/qordia/releases) has, beside its four MSIs,
`qordia-policy-<version>.zip` with the templates for that version's settings:

| File | For |
|---|---|
| `Qordia.admx` and `en-US/Qordia.adml` | Group Policy and Intune, on Windows |
| `app.qordia.desktop.mobileconfig` | A configuration profile for Jamf or another MDM, on macOS |
| `policy.json` | A sample policy file, for the MSI's `POLICYFILE` or for Linux |

Use the templates of the newest version you deploy. `Qordia.admx` needs no other ADMX file.

## Intune

**Settings.** Import `Qordia.admx` and its `en-US/Qordia.adml` as Microsoft describes in
[importing ADMX files](https://learn.microsoft.com/mem/intune/configuration/administrative-templates-import-custom),
then make a configuration profile from the imported template, and assign it to devices.

**The MSI.** Add the MSI for every user, `qordia-<version>-x64.msi`, as a Windows app (Win32) from
a package that the Microsoft Win32 Content Prep Tool makes of a folder holding the MSI, detected
by the MSI's product code, and with x64 alone as the architecture it requires:

```powershell
msiexec /i qordia-0.2.0-x64.msi /qn
```

To install it with a policy file rather than a profile, put the file in that folder, and install
with a script that gives `POLICYFILE` its full path, such as `install.cmd`:

```bat
msiexec /i "%~dp0qordia-0.2.0-x64.msi" /qn POLICYFILE="%~dp0qordia-policy.json"
```

Add `qordia-<version>-arm64.msi` in the same way as another app, which requires Arm64 alone.

## Configuration Manager

Make an application with a Windows Installer deployment type from the MSI for every user, which
detects the install by the MSI's product code, and install it for the system, whether or not a user
is logged on. Give it a requirement that the operating system is x64, and the Arm64 MSI an
application of its own that requires Arm64. With a policy file, put the file and the `install.cmd`
above in the content folder, and make `install.cmd` the installation program: the client runs it
from a cache folder whose path changes, which `%~dp0` finds. Each version is an application of its
own, as versions [stay side by side](deploy.md#versions-side-by-side).

## Group Policy

**Settings.** Copy `Qordia.admx` to the central store, `\\<domain>\SYSVOL\<domain>\Policies\PolicyDefinitions`,
and `en-US\Qordia.adml` to its `en-US` folder.

**The MSI.** Put the MSI for every user on a share that computers can read, and assign it under
Computer Configuration, Policies, Software Settings, Software installation, with its UNC path. It
installs when the computer next starts. Assign each architecture's MSI in a Group Policy Object of
its own, with a WMI filter on the processor: `SELECT * FROM Win32_Processor WHERE Architecture = 9`
for x64, and `= 12` for Arm64. Software installation takes properties only through a
transform, so set policy with the templates rather than `POLICYFILE`.

## Jamf

**Settings.** Edit `app.qordia.desktop.mobileconfig` as [machine policy](policy.md#where-policy-lives)
says, upload it to Jamf Pro as a configuration profile, and scope it to your Macs.

**The runtime.** Until Qordia has an installer for macOS, give Macs a desk's own installer: [`qordia package --installer`](cli.md#an-installer) on a Mac writes a DMG of the
runtime's app with the desk. Jamf deploys packages, so make one of the app first, such as with
`pkgbuild --component "Acme Desk.app" --install-location /Applications acme-desk.pkg` or with Jamf
Composer, and upload it.
