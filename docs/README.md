# What Qordia is

Qordia is a free, open-source platform that turns web apps into one desktop. Each app runs in a native
window of its own, whatever it is built with, and the apps work together: pick a customer in one, and the
others turn to it. It runs on Windows, and [macOS is in beta](platforms.md#macos).

It is for anyone who wants web apps on the desktop: one developer, who makes a desk of a web app or two and
gives people [an installer](cli.md#an-installer) of it, or a company that brings together the apps of many
teams.

A set of apps that belong together is a **desk**. One file, the [manifest](manifest.md), describes
it: which apps it has, where they are, and which open together. The program that reads the file is
the **runtime**, and the same runtime runs every desk, so nobody compiles anything to make one.

Apps talk through [FDC3 3.0](fdc3.md), an open standard looked after by FINOS. A window can be on a
**channel**, which a coloured dot with a number shows before its title. What an app
broadcasts on its channel, every other app on that channel hears.

Everything around the apps is a [module](modules.md): the dock, the launcher, notifications,
settings, and the box that asks which app should open something. You can change them, or write your
own.

## Where to go next

| You want to | Start with |
|---|---|
| See it run | [Build and run a desk](start.md) |
| Build a desk with Claude Code, Codex, Copilot or Cursor | [Build with an AI coding tool](ai-coding-tools.md) |
| Put your web apps on a desk | [The desk manifest](manifest.md) |
| Bring the apps of several teams together | [Micro-frontends on the desktop](micro-frontends.md) |
| Move apps from another desktop container | [Move your apps to Qordia](moving-to-qordia.md) |
| Have an app tell the others what is picked | [FDC3 3.0 in Qordia](fdc3.md) |
| Have windows snap to each other, or share one as tabs | [Snapped windows and tabs](windows.md) |
| Start Excel or another program from the desk | [Native apps](native-apps.md) |
| Keep what users arrange and pick | [Save layouts and state](save-state.md) |
| Have it follow them to other computers | [Run your own server](run-a-server.md) |
| Put an AI agent on a desk | [The copilot](copilot.md), and what [agents](agents.md) may do |
| Write an agent yourself | [Write an agent](write-an-agent.md) |
| Let it ask models and MCP servers | [Models and MCP servers](gateway.md) |
| Use a desk from Claude Desktop, VS Code or Cursor | [The desk as an MCP server](mcp.md) |
| Add to the desk itself | [Writing a module](modules.md) and [themes](theming.md) |
| Give people your desk as a program to install | [An installer](cli.md#an-installer) |
| Decide whether it may run at work | [The page for IT](it.md) and [supported platforms](platforms.md) |
| Pick a file from a release | [Which file to download](downloads.md) |
| Change Qordia | [How to contribute](CONTRIBUTING.md) |

## What is not here yet

Qordia is on npm and GitHub. Making a desk needs only Node.js: `npx create-qordia my-desk`
([build and run a desk](start.md)). Its MSIs are not signed with Authenticode yet, so SmartScreen
warns a user who downloads one. It is tested on Windows 11. The macOS version is a beta: it builds
and passes its tests on CI, and nobody has used a desk on a Mac yet.
