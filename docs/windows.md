# Snap windows together

On Windows, the windows of a desk's apps meet each other as the user drags them. From then on they are a
group: they move as one, and come back as one when the desk opens again. No app has to do anything for
it, and a desk changes it with [a few lines of its manifest](#settings). On macOS and Linux windows stay
apart. It comes with the release after 0.1.0-rc.3.

## What users do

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

## What a group does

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

Groups are part of [a saved layout](save-state.md): the user's last session, the workspaces they save and
those of the team.

## Settings

| In the manifest | The user's setting | What it does | Default |
|---|---|---|---|
| `windows.snap` | `qordia.desk.snapWindows` | Whether windows snap together | `true` |
| `windows.snapDistance` | `qordia.desk.snapDistance` | How near they have to be, from 4 to 48 logical pixels | `12` |

```json
"windows": { "snap": true, "snapDistance": 20 }
```

A change applies at once, and turning it off ends the groups there are. The
[team file](manifest.md#team-defaults) can set both, and [machine policy](policy.md#locked-settings) can
lock them.

## In an app

`windows.current()` and `windows.list()` say which windows each is snapped to, and `window.arranged` tells
when that changes:

```js
import { events, windows } from '@qordia/platform';

const { snapped } = await windows.current();
console.log(`${snapped.length} windows move with this one`);
await events.on('window.arranged', ({ window }) => console.log(window.title, window.snapped));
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
```

| Call | What it needs |
|---|---|
| `windows.snap(instanceId, to, side)` | That the app [controls](platform.md) both windows |
| `windows.unsnap(instanceId)` | That it controls the window |
| `windows.move(..., { group: true })` | That it controls every window of the group |
| `windows.open(appId, { snapTo })` | `apps.launch`, and that it controls the window in `snapTo` |

An app controls its own windows, and with `windows.manage` every one. `side` is `left`, `right`, `top` or
`bottom`. A window goes where **Snap to** would put it, but never by moving one that the app may not
control.

`windows.snap` says why it cannot, by the `code` of its error:

| `code` | Why |
|---|---|
| `conflict` | There is no room, the user is dragging a window, or one is minimised, maximised, snapped by Windows itself or on another virtual desktop |
| `unavailable` | Windows do not snap together: on macOS and Linux, or as a [setting](#settings) or machine policy has it |
| `limit_exceeded` | The group has 32 windows |
| `permission_denied` | The app does not control both |

`windows.unsnap`, and `windows.move` with `group`, also fail with `conflict` while the user drags a window.

A window that opens with `snapTo` opens in any case, unless the app may not do it. If it cannot be snapped,
or the other window has closed, it opens where any other would, and its `snapped` is empty. `snapTo` and
`position` do not go together.

[Agents](agents.md) snap no windows and move no groups. A runtime from before these calls refuses them, and
opens or moves a window as if `snapTo` and `group` were not there.
