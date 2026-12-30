# Save layouts and state

A desk remembers its windows by itself. What an app shows in them is the app's to save, with a few
lines of code. None of this needs a server: a [server of your own](run-a-server.md) is what takes it
to a user's other computers.

## What the desk saves by itself

Every 30 seconds, and when the user quits, the desk saves which windows are open, where they are, which
are maximised, [snapped together or tabs](windows.md) of one another, the
[route](platform.md#open-an-app-at-a-route) each opened at, their channels and what those held. It opens with
them the next time. They stay on the computer, in a file that is [encrypted](data-protection.md#the-desks-file-is-encrypted).
[`state.local`](manifest.md#layouts-and-state) in the manifest says how often, or keeps them off the
disk.

A desk opens with the first of these that has a window in it:

1. the user's last session;
2. the workspace the user chose as their default, with `workspaces.setDefault`;
3. the team's workspace that `state.defaults.workspace` in the manifest names;
4. the apps of `platform.startWorkspace` in the manifest.

Layouts that a runtime of version 0.1.0-rc.3 or older saved still open. The other way round they do not,
which matters where a user's computers get a newer runtime on different days. The older one passes over a
newer layout in the list above, and neither restores nor changes a workspace that a newer one saved. It
does save its own session in place of the last one, whose groups, tabs and maximised windows are then gone.

## Save what an app shows

Run `npm install @qordia/platform` in the app's folder. It has two ways to keep something:

| Keep | With | Such as |
|---|---|---|
| Something of one window, as part of the layout | `app.onSaveState` and `app.getSavedState` | How far it is scrolled, the customer it shows |
| Something of the app, the same in all its windows | `state.set` and `state.subscribe` | The columns the user picked, a watchlist |

```js
import { app, state } from '@qordia/platform';

// One window: what it kept when the desk was last saved, or null in a new window.
const saved = await app.getSavedState();
if (saved !== null) showCustomer(saved.customer);
await app.onSaveState(() => ({ customer: currentCustomer() }));

// The app: the columns now, or null before there are any, and each time they change.
await state.subscribe('columns', (columns) => showColumns(columns ?? ['name', 'price']));
// Call this when the user picks others, not as the page loads.
const pickColumns = (columns) => state.set('columns', columns);
```

Each is any JSON of up to 64 KiB. To share a key with the user's other apps, see
[the scopes](platform.md#state).

## Save a layout under a name

Users do this in the launcher. Press Ctrl+Space in a window of the desk, type `save`, pick
**Save as a workspace…** and type a name. The launcher then finds the workspace by that name, and
picking it closes the windows that are open and opens its own. For a name that is taken, the launcher
offers to replace that workspace. **Delete a workspace…** lists the user's own, and asks before it
deletes one.

With no window open there is nothing to save, so the desk refuses. On a desk that
[keeps nothing on the computer](manifest.md#layouts-and-state) and has no storage service, a saved
workspace lasts until the desk quits.

The launcher offers this where it has the permission `workspaces.manage` and its setting
`searchWorkspaces` is on, as both are by default. To save from a button of your own, give your app or
module that permission and call [`workspaces.save`](platform.md#workspaces), which replaces a
workspace of the same name without asking:

```js
import { workspaces } from '@qordia/platform';

saveButton.addEventListener('click', async () => {
  try {
    await workspaces.save(nameBox.value.trim());
    note.textContent = 'Saved';
  } catch (error) {
    note.textContent = error.message;
  }
});
```

## Take it to the user's other computers

With a storage service, a user's saved layouts, state, settings, theme and the apps they pinned to the
dock follow them. The desk
needs [sign-in](manifest.md#sign-in), so that the service knows whose they are, and the service's
address:

```json
"state": {
  "remote": { "url": "https://state.acme.example", "scopes": ["api://qordia-state/documents"] }
}
```

The apps' code stays as it is. The desk sends each change within seconds, and keeps those made
offline until it can. These stay on the computer:

- the last session, so on a new computer the desk opens with the user's default workspace, or the
  next in [the list above](#what-the-desk-saves-by-itself);
- what an app sets with `sensitive: true` or in the `machine` scope;
- where the user left the dock;
- what web pages store for themselves, such as cookies.

[Run your own server](run-a-server.md) sets one up.

## Give a layout to the team

A user with one of the desk's admin roles can give everyone, or everyone with a role, a copy of a
layout of theirs, with `workspaces.publish`. That needs a storage service that knows the desk's
roles: see [team layouts by role](storage-server.md#team-layouts-by-role).
