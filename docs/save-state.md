# Save layouts and state

A desk remembers its windows by itself. What an app shows in them is the app's to save, with a few
lines of code. None of this needs a server: a [server of your own](run-a-server.md) is what takes it
to a user's other computers.

## What the desk saves by itself

Every 30 seconds, and when the user quits, the desk saves which windows are open, where they are,
their channels and what those held. It opens with them the next time. They stay on the computer, in
a file that is [encrypted](data-protection.md#the-desks-file-is-encrypted).
[`state.local`](manifest.md#layouts-and-state) in the manifest says how often, or keeps them off the
disk.

A desk opens with the first of these that has a window in it:

1. the user's last session;
2. the workspace the user chose as their default, with `workspaces.setDefault`;
3. the team's workspace that `state.defaults.workspace` in the manifest names;
4. the apps of `platform.startWorkspace` in the manifest.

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

Users find their saved layouts in the launcher (Ctrl+Space), and picking one opens it. Nothing that
comes with Qordia has a button that saves one yet, so give your desk a module that does:

```sh
npx qordia add module save-layout
```

In `modules/save-layout/qordia-module.json`, ask for the permission, and add a command to the tray
menu. Its id starts with the module's own `id`, here that of a desk called `my-desk`:

```json
"permissions": ["workspaces.manage"],
"contributes": {
  "commands": [
    { "id": "my-desk.save-layout.show", "title": "Save this layout", "tray": true }
  ]
}
```

In the desk's `qordia.json`, grant it the permission, as `add` lists a new module with none:

```json
{ "source": "./modules/save-layout", "permissions": ["workspaces.manage"] }
```

Then replace `modules/save-layout/src/index.js`:

```js
import { defineModule } from '@qordia/module';

export default defineModule({
  async activate({ commands, window, workspaces }) {
    const form = document.createElement('form');
    const name = document.createElement('input');
    name.required = true;
    name.setAttribute('aria-label', 'Name of the layout');
    const save = document.createElement('button');
    save.textContent = 'Save';
    form.append(name, save);
    document.body.append(form);
    form.addEventListener('submit', async (event) => {
      event.preventDefault();
      await workspaces.save(name.value.trim());
      await window.hide();
    });
    await commands.handle('my-desk.save-layout.show', () => window.show({ focus: true }));
  },
});
```

Saving under a name that is there replaces that layout. An app can do the same with
[`workspaces`](platform.md#workspaces), if its manifest entry has the permission.

## Take it to the user's other computers

With a storage service, a user's saved layouts, state, settings and theme follow them. The desk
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
- what web pages store for themselves, such as cookies.

[Run your own server](run-a-server.md) sets one up.

## Give a layout to the team

A user with one of the desk's admin roles can give everyone, or everyone with a role, a copy of a
layout of theirs, with `workspaces.publish`. That needs a storage service that knows the desk's
roles: see [team layouts by role](storage-server.md#team-layouts-by-role).
