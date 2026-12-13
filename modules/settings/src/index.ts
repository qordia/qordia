/**
 * Qordia's settings page: every setting of the desk and the key of each command, with where each
 * comes from, for the user to give their own or take it back. What machine policy locks shows as
 * locked and stays as it is.
 *
 * @packageDocumentation
 */
import { defineModule } from '@qordia/module';
import { adoptKit, failures, serially } from '@qordia/ui-kit';

import { STYLE, header, tabs } from './page';
import { SettingsList } from './settings';
import { ShortcutList } from './shortcuts';
import { english } from './strings';

const failed = failures('the settings page');

export default defineModule({
  strings: { en: english },
  async activate({ commands, deskSettings, module, strings, theme, window }) {
    adoptKit(STYLE);
    const top = header(strings);
    const settings = new SettingsList(deskSettings, strings);
    // Both are read again as the page shows, one reading of each at a time: settings tell of each
    // change, but a reading may answer after it; keys tell of none, so they are read again after
    // each change too.
    const relistSettings = serially(() => settings.list(), failed('list the settings'));
    const relistKeys = serially(() => shortcuts.list(), failed('list the keys'));
    const shortcuts = new ShortcutList(deskSettings, relistKeys, strings);
    document.body.replaceChildren(
      top.element,
      ...tabs(
        [
          [strings.text('settingsTab'), settings.element],
          [strings.text('shortcutsTab'), shortcuts.element],
        ],
        strings.dir,
      ),
    );
    await deskSettings.onChange((setting) => {
      settings.show(setting);
    });
    await theme.subscribe(top.show).catch(failed('follow the look'));
    await commands.handle(`${module.id}.show`, async () => {
      relistSettings();
      relistKeys();
      await window.show({ focus: true });
    });
    relistSettings();
    relistKeys();
  },
});
