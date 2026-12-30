# Snapped windows and tabs

On Windows, the windows of a desk's apps meet each other as the user drags them, and share one window as its
tabs. No app has to do anything for either, and a desk changes both with
[a few lines of its manifest](#settings). On macOS and Linux windows stay apart. Snapping and tabs come with
the release after 0.1.0-rc.3.

## Snap windows together

Windows that meet are a group from then on: they move as one, and come back as one when the desk opens
again.

| To | Do this |
|---|---|
| Snap a window to another | Drag it near the other's edge, or drag its own edge there |
| Move a group | Drag any of its windows by the title bar |
| Resize two windows at once | Drag the edge they share. It stops where one of them can get no smaller |
| Take a window out of its group | Drag it with Ctrl held. With Ctrl it meets nothing, either |
| Put back what a drag has moved | Press Escape before letting go |

A window also leaves its group once it no longer touches the others, such as after it got smaller at the
edge they shared.

### Without the mouse

The menu of an app's window opens with Alt+Space, or by a click on the icon in its title bar:

- **Snap to** lists the desk's other windows by title, and for each the four sides to go to. The window
  goes there, past any other of the group that is in the way, and joins the group. If the screen has no
  room for it there, the whole group moves over, or gets smaller. If they cannot get that small, all stay
  as they were. Windows that are minimised or maximised are not listed.
- **Leave the group** takes the window out, and leaves it where it is.

### What a group does

- Clicking one window brings all of them to the front.
- Minimising one minimises all, and restoring one restores all.
- A maximised window leaves the others where they are, and is back among them once it is restored. So is
  one that shows its page on the full screen.
- A window that an app moves moves alone, unless the app [asks for its group](#in-an-app). It leaves its
  group if it no longer touches the others.
- After a monitor goes away, the group comes back to a screen that is still there as one, smaller if it
  has to be.
- Windows' own snapping works as before: drag a window to an edge of the screen, or use Win with an arrow
  key. A window that Windows puts there joins no group, and **Snap to** does not list it.

A group has up to 32 windows. The dock and other modules belong to none.

## Tabs

A window that apps share shows the page of one of them, under a strip with a tab for each.

| To | Do this |
|---|---|
| Make a window a tab of another | Drag it by its title bar onto the title bar of the other, or onto its tabs. The other's title bar changes colour, or a line shows the place among the tabs |
| Change the order | Drag a tab along the strip |
| Take a tab out | Drag it out of the strip. It is a window under the pointer then, which can go on to another title bar |
| Close a tab | Click its ✕, or click it with the middle button |
| Close them all | Close the window |
| Do any of this from a menu | Click the tab with the right button |

A window of a group makes no tab, unless Ctrl is held to take it out. Escape before letting go puts the
window back where the drag began.

### From the keyboard

| Keys | What they do |
|---|---|
| Alt+Space, then T | **Tab with** lists the desk's other windows by title. The window becomes a tab of the one picked |
| Ctrl+Tab, Ctrl+Shift+Tab | The next tab, the one before |
| Ctrl+1 to Ctrl+9 | The first to the ninth tab |
| F6 | From the page to the tabs, and back |
| Left and Right, Home and End | On the tabs, go to another one |
| Shift+F10 | On the tabs, opens the menu: **Move to a new window**, **Move left**, **Move right**, **Move to window** and **Close** |
| Delete | On the tabs, closes one |

A page that uses Ctrl+Tab, Ctrl with a digit or F6 itself keeps them, if it cancels the key's event.

### What tabs do

- The title bar, the taskbar and Alt+Tab show the title and the icon of the tab in front, and the title bar
  shows its [channel](fdc3.md#the-channel-of-a-window). An app's title is the same in each of its tabs, unless
  the app has [each take the title of its page](platform.md#open-an-app-at-a-route).
- A page goes on as it moves between windows: it is not loaded again, and keeps what it holds, its
  connections and its FDC3 listeners.
- A page behind another tab is hidden, as in a browser: its timers run about once a second, and it draws
  nothing. What other apps send it still reaches it at once.
- A window with tabs is one window of a group, and minimises, maximises and moves as one.
- If one app may not show in screenshots, [the whole window](data-protection.md) is out of them for as long
  as its tab is there.
- With one tab left, that app has a window of its own again, in the same place.

A window has up to 32 tabs. An app whose size the user cannot change is no tab, and neither are the dock and
other modules.

## Saved layouts

Groups and tabs, their order and the one in front are part of [a saved layout](save-state.md): the user's
last session, the workspaces they save and those of the team. With tabs off, the same layout opens each tab
as a window.

## Settings

| In the manifest | The user's setting | What it does | Default |
|---|---|---|---|
| `windows.snap` | `qordia.desk.snapWindows` | Whether windows snap together | `true` |
| `windows.snapDistance` | `qordia.desk.snapDistance` | How near they have to be, from 4 to 48 logical pixels | `12` |
| `windows.tabs` | `qordia.desk.tabs` | Whether windows share one as tabs | `true` |
| `windows.tabIcons` | `qordia.desk.tabIcons` | Whether a tab has its app's icon | `true` |
| `windows.tabCloseButtons` | `qordia.desk.tabCloseButtons` | Whether a tab has a button that closes it | `true` |
| `windows.tabChannels` | `qordia.desk.tabChannels` | Whether a tab has a dot in the colour of its channel | `true` |

```json
"windows": { "snap": true, "snapDistance": 20, "tabCloseButtons": false }
```

A change applies at once. Turning snapping off ends the groups there are, and turning tabs off gives each
app its own window back. The [team file](manifest.md#team-defaults) can set all of these, and
[machine policy](policy.md#locked-settings) can lock them.

## In an app

`windows.current()` and `windows.list()` say which windows each is snapped to, which are tabs of the same
window, and whether it is `shown`: in front, and neither minimised nor hidden. `window.arranged` tells when the first two
change, and `window.stateChanged` when the last does:

```js
import { events, windows } from '@qordia/platform';

const { snapped, tabs, shown } = await windows.current();
console.log(`${snapped.length} windows move with this one, which is one of ${tabs.length} tabs`);
await events.on('window.arranged', ({ window }) => console.log(window.title, window.tabs));
```

An app does from its code what its user does with the mouse:

```js
const me = await windows.current();
// Opens a chart to the right of this window, snapped to it.
const chart = await windows.open('chart', {
  snapTo: { instanceId: me.instanceId, side: 'right' },
});
// Moves both.
await windows.move(me.instanceId, { x: 40, y: 40 }, { group: true });
// Takes the chart out, and snaps it again, below this one.
await windows.unsnap(chart.instanceId);
await windows.snap(chart.instanceId, me.instanceId, 'bottom');
// Makes it the first tab of this window, and a window of its own again.
await windows.tab(chart.instanceId, me.instanceId, 0);
await windows.untab(chart.instanceId, { x: 700, y: 40 });
// Opens another as a tab.
await windows.open('news', { tabWith: me.instanceId });
```

| Call | What it needs |
|---|---|
| `windows.snap(instanceId, to, side)` | That the app [controls](platform.md) both windows |
| `windows.unsnap(instanceId)` | That it controls the window |
| `windows.move(..., { group: true })` | That it controls every window of the group |
| `windows.tab(instanceId, onto, index)` | That it controls both windows. Without `index` the tab is the last one |
| `windows.untab(instanceId, position)` | That it controls the window. Without `position` it goes a little aside |
| `windows.open(appId, { snapTo })`, `{ tabWith }` | `apps.launch`, and that it controls the other window |

An app controls its own windows, and with `windows.manage` every one. `side` is `left`, `right`, `top` or
`bottom`. A window goes where **Snap to** would put it, but never by moving one that the app may not
control. What an app does to the place or the state of a tab, it does to the window that shows it, so it has
to control every tab there. `windows.focus` brings a tab to the front too.

These calls say why they cannot, by the `code` of their error:

| `code` | Why |
|---|---|
| `conflict` | The user is dragging a window, or one is [hidden](platform.md#hide-a-window). To snap: there is no room, or a window is minimised, maximised, snapped by Windows itself or on another virtual desktop. For tabs: the user cannot change the size of one, or the app does not control every tab |
| `unavailable` | Windows do not snap together, or have no tabs: on macOS and Linux, or as a [setting](#settings) or machine policy has it |
| `limit_exceeded` | The group has 32 windows, or the window 32 tabs |
| `permission_denied` | The app does not control both |

A window that opens with `snapTo` or `tabWith` opens in any case, unless the app may not do it. If it cannot
be snapped or be a tab, or the other window has closed, it opens where any other would, and its `snapped` or
`tabs` is empty. The two do not go together, nor either with `position`, nor `tabWith` with `size`.

[Agents](agents.md) snap no windows, make no tabs and move no groups. A runtime from before these calls
refuses them, and opens or moves a window as if `snapTo`, `tabWith` and `group` were not there.

Several tabs may be of one app, each at [a route of its own](platform.md#open-an-app-at-a-route).
