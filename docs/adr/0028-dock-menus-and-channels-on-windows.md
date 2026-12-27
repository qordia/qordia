# 0028: Menus in the dock, and the channel on each window

- Status: accepted
- Date: 2026-12-25, changed 2026-12-26 once people had seen it: an app has one button, and which signs
  of its channel a window has by default; and 2026-12-27: one menu of all apps, not one for each category,
  which is a panel of its own beside a floating dock, and icons for categories and buttons
- Milestone: none yet; Part D of the build plan has window management
- Changes: ADR 0009, where a module keeps no state of its own but its settings

## Context

The dock floats, goes along an edge where the user drags it, and has buttons for the launcher and the
settings. Three things that people who come from other desktops ask for are still missing:

- **Menus.** The dock has a tile for each app, side by side. A desk of forty apps needs groups that open.
- **The dock as the user left it.** It forgets where it floated when the desk starts again, and nobody
  can pin the apps they use most.
- **The channel on the window it belongs to.** People see and change an app's channel only in the dock.
  With eight windows open, they look for the window's name in the dock to learn what the window in front
  of them follows.

## Decision: the dock

- **Each app has one button**, open or not, with a line under it while it is open. A tile to open the app
  and a second button for each of its windows looked the same, and nobody could tell the launcher from
  the taskbar. The windows of an app that has several show in the bar beside its button, not in a menu
  over it: the bar grows only by a few buttons, while a taller window along an edge would cover the
  windows under it from end to end.
- **One menu has all the apps, under the `categories` their manifest entries have.** Its button is the
  dock's first. A button for each category would need an icon, which a category may not have: along a side
  of the screen, Market data and Messages would both be an M. And the bar would grow with each category.
  Beside the menu, the bar has the apps that are pinned or open. An app with no category keeps its button,
  so a desk that gives none looks as it did.
- **The desk names, orders and draws the categories, and may change any icon in the dock.** Its manifest
  lists `categories`, each with a title and an icon if it has them, and gives a module's dock items other
  icons by their ids, as it gives commands other keys. **All apps** is a dock item with a command like any
  other, so its icon and its key change the same way; the dock keeps it first. The runtime works out which
  apps are in which category, and tells only a module that may open apps, and only of the user's own: a
  category's title would else tell people of apps they do not have. An icon is a file the desk reads as it
  opens, not a name from a set of ours, as every desk has a brand.
- **The menu is part of the dock's own window.** The window grows away from its edge as the menu opens, and
  shrinks as it closes. The menu then has the theme's look, the icons of apps, and closes at Escape or
  once the user goes elsewhere, as the launcher does. The kernel opens no second window for it.
- **The bar never changes as the menu opens.** A floating dock that became as wide as its menu looked like
  another dock. So its menu is a panel of its own, 8 pixels over or under the bar, and what is behind the
  dock shows between them. A dock along an edge is as long as its menu already, so there the two touch. ADR
  0010 has how the window shows only these two parts, on Windows, and how the bar holds still.
- **The dock is solid under a theme with a backdrop.** Windows draws Mica and Acrylic over a whole window,
  between the bar and its menu too, and only while the window has the keyboard.
- **`windows.apps()` gives each app's categories** beside FDC3's metadata, which has no field for them.
  FDC3's own calls answer as before. The type is FDC3's with that one field more, so it is written by
  hand: a schema of ours would copy FDC3's.
- **Pins and the place are state, not settings.** A setting is one text, number or yes-or-no that a desk
  can preset and policy can lock. A list of pins and a place on a named monitor are neither. Modules get
  `state.get` and `state.set`, which only apps have now, with a store of their own for each module's id.
  The place stays on its computer, as a monitor does. The button that pins an app is in the row that a
  right click shows beside the app's button. Pinned apps come first and the others stay, so the dock
  is the same until somebody pins one.
- **A dock item may show a count**, such as unread notifications: `dock.setBadge(id, count)`, which only
  the module that contributes the item may call.
- **The user can put the dock along an edge of any monitor**, not only the primary one. Windows keeps an
  edge for an app bar on any monitor, so `reserve` can work there too.

## Decision: the channel on each window

- **A dot with the channel's number shows before the title**, in the channel's colour. The number goes
  with the colour, as some people cannot tell the colours apart. The desk or the user can also have the
  title say the channel, "Chart (Channel 2)", and the border take its colour. Both are off by default, as
  coloured borders drew the eye away from the apps. Only Windows 11 lets a program colour one
  window's border, and it draws none on a maximised window, where the title still says it. In a contrast
  theme no border has a colour of ours. While a window has the mark of an agent that changed it (ADR
  0024), the agent's colours and words go first.
- **The window's system menu gets a Channel submenu.** It opens from the icon in the title bar, by a
  right click on the title bar and with Alt+Space, so it works with the keyboard and with screen
  readers. The desk draws nothing and the app's page cannot cover or forge it.
- **An app can leave it out** in its manifest entry, for one that has no use for channels.
- **The dock can show a ring for each window's channel**, which also changes it. It is off by default, as
  the window shows its own.

A button in the title bar beside Minimise would be easier to find. It needs a window of our own over the
title bar, which has to follow each move, answer screen readers and leave snap layouts working, on
Windows and again on macOS. That is more than the system calls ADR 0010 allows, so it would start with a
spike, once people have used the menu.

## What we looked at and did not choose

- **The system's own popup menu for the dock's menus.** It comes with keyboard and screen reader
  support. But the runtime's event loop stands still while one is open, so an agent's approval could not
  show; the page does not learn that it closed; and it takes neither the theme nor the apps' SVG icons.
- **A second webview as the title bar.** ADR 0018 still holds: Tauri keeps it behind `unstable`.
- **A channel button that the desk draws inside the app's page.** The page could cover it, or draw one
  that looks the same.
- **Pins as a setting that holds a list.** Every settings page, policy and team file would have to learn
  lists for one module.

## Consequences

- Each part can be built alone. The channel on each window comes first, as it needs no new API.
- `state` for modules is a new permission-free call: a module can store only under its own id, within
  the limits apps have.
- The menu in the system menu is Windows first. macOS has no such menu, and no icon in the title
  bar, so a desk that runs there turns on the dock's rings for people to change a channel.
