# Accessibility

Qordia's own windows are made to meet [WCAG 2.2](https://www.w3.org/TR/WCAG22/) A and AA: the dock,
launcher, notifications, intent resolver, settings and inspector, the sign-in, splash and About pages,
the tabs of a window that apps share, and the [copilot](copilot.md). What was checked, and what was not yet, is in the [conformance report](accessibility-conformance.md),
which is a draft. The apps on a desk are their developers' to check.

## For people who use a desk

**By keyboard.** Everything the desk does has a way there without a pointer:

| To | Do this |
|---|---|
| Open an app, restore a layout, run any command | Press Ctrl+Space in a window of the desk, then type its name |
| Save the open windows as a workspace, or delete one | Press Ctrl+Space, type "save" or "delete", then pick it |
| Go to the dock | Run "Show the dock" from the launcher, then press Tab |
| Open an app from the dock | Press Enter on **All apps**, on a desk that has it, or the key the desk gives `qordia.dock.open-menu`, then the arrow keys. Tab goes to the pin beside each app |
| Put a window on another channel | On Windows, press Alt+Space in the window, then H, then pick the channel. Where the dock's `showChannels` is on, also press the round button after the window there, then the channel's number |
| Snap a window to another | On Windows, press Alt+Space in the window, then P, and pick the other window and the side of it. G in place of P takes it out of its [group](windows.md) |
| Have windows share one as tabs | On Windows, press Alt+Space in the window, then T, and pick the other one |
| Go between tabs, move one or take one out | Ctrl+Tab goes to the next, and F6 to the tabs, where Shift+F10 opens the menu of one. [All keys](windows.md#from-the-keyboard) |
| Read notifications, and press their buttons | Run "Show notifications" from the launcher or the tray menu |
| Pin an app to the dock, or unpin it | On its button in the dock, press Shift+F10 or the menu key, then Tab to the pin |
| Move the dock | Press the arrow keys on its grip, which take it off an edge too. Its setting `position` puts it on an edge |
| Reach the tray menu | Press Windows+B, then the arrow keys |
| Give any command a key of its own | Open Settings from the tray menu, then Shortcuts |

Escape closes the launcher, the notification history, the intent resolver and the dock's menu, and hides
an app's windows and the channels in the dock. While the launcher saves or deletes a workspace, it goes
back a step.

**With a screen reader.** Each page says its language and its name. Notifications that the desk shows
in the corner are announced as they come, but many screen readers stay silent about a window that is not
in front. So set "Toasts" to `os`: the desk then sends them to the operating system, whose notifications
screen readers know. Either way they stay in the history.

A window's channel is an icon in its title bar, which screen readers do not read. Turn on "Channel name
on windows" in the settings, and the window's title says it. The menu with Alt+Space, then H, marks it
too.

**With less time pressure.** "Toast duration" sets how long a notification shows, up to an hour, and the
history [keeps it](modules.md#showing-notifications) after that.

**With other colours or sizes.** The desk follows the system's light or dark mode, its contrast themes
and its setting for animations, and the display's scale, from window to window. A window with a title bar
also zooms with Ctrl and the mouse wheel, or Ctrl and +, - or 0, on Windows. Where a desk
[blocks printing or downloads](data-protection.md), only the wheel zooms: enlarge the display's scale
instead. A channel shows its number as well as its colour, on windows and in the dock.

## For app and module developers

- Use the theme's tokens. Those of the default theme meet AA contrast, and `qordia theme validate` checks
  any other ([theming](theming.md#checking-a-theme)).
- `@qordia/ui-kit` has buttons and lists that work by keyboard, and `adoptKit` draws a ring around
  whatever has the focus. Draw your own with `outline`: contrast themes show no shadows or backgrounds.
- `@qordia/module` gives a module's page its title, and the language and direction of its strings.
- Check the result with [axe](https://github.com/dequelabs/axe-core) and with the Tab key, then listen to
  it with a screen reader. Programs do not find every problem.

## How Qordia is checked

`pnpm test:accessibility` opens every page of `qordia theme preview`, which shows Qordia's modules in
light, dark and a contrast theme, in Microsoft Edge, and the copilot at each stage of a chat. It fails if axe finds any WCAG A or AA problem, if Tab
does not reach a control, or if one does not show that it has the keyboard. The tests of the real runtime run
axe as well: on the modules and the splash (`pnpm test:theme`), the sign-in page (`pnpm test:sign-in`) and the
page of an app that stopped (`pnpm test:resilience`). All of them run in CI, on Windows.

No program can hear. Before a release, do this with Narrator (Windows+Ctrl+Enter),
[NVDA](https://www.nvaccess.org/) and, on a Mac, VoiceOver (Cmd+F5), with the screen off if you can:

1. Open the launcher, type part of an app's name, and hear how many results there are. Open the app.
   Save the desk as a workspace: each step says what Enter does. Save it again under that name, then
   delete it.
2. Run "Show the dock". Go through it with Tab: each button says what it does, and whether its app is open. Open a
   second window of an app, press its button, and go through its windows: each says its channel. With
   `showChannels` on, put one on another channel. On Windows, do it from the window's own menu too, with
   Alt+Space. Press Shift+F10 on an app's button, and pin the app. On a desk whose apps have categories,
   open **All apps** with Enter, and go through it with the arrow keys and Tab: each category says its
   name, and each app whether it is open.
3. Have an app raise an intent that two apps handle. The question is read before the first choice.
4. Have an app send a notification, once with each value of "Toasts". Then press its button from the
   history.
5. In Settings, change a setting, type a wrong number, and hear why it is refused.
6. Sign out, then in.
7. On a desk with the copilot, ask it to open an app. Hear that it is waiting, and go to the desk's question.
   Allow it, and hear the answer once it is whole. Ask again and deny it. Then open **Chats**, go back to the
   first one and delete it.
