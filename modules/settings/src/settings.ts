import type { DeskSettings, SettingInfo, SettingValue } from '@qordia/module';
import { redraw } from '@qordia/ui-kit';

import { problemOf, replace, row, sections } from './page';
import type { OwnStrings } from './strings';

/** Gives a setting the user's new value. */
type Give = (value: SettingValue) => void;

/** A list to pick one of `allowed` from, each shown as its label in `labels`, `value` picked. */
function choice(
  allowed: SettingValue[],
  labels: readonly string[] | undefined,
  value: SettingValue,
  give: Give,
): HTMLSelectElement {
  const select = document.createElement('select');
  select.append(
    ...allowed.map((each, index) => {
      const option = document.createElement('option');
      option.value = String(index);
      option.textContent = labels?.[index] ?? String(each);
      option.selected = each === value;
      return option;
    }),
  );
  select.addEventListener('change', () => {
    const picked = allowed[Number(select.value)];
    if (picked !== undefined) give(picked);
  });
  return select;
}

/** A field for `setting`'s number, whole for an integer, within its minimum and maximum. */
function numeric(setting: SettingInfo, give: Give, notNumber: () => void): HTMLInputElement {
  const { type, minimum, maximum } = setting.declaration;
  const input = document.createElement('input');
  input.type = 'number';
  input.step = type === 'integer' ? '1' : 'any';
  if (minimum !== undefined) input.min = String(minimum);
  if (maximum !== undefined) input.max = String(maximum);
  input.value = String(setting.value);
  input.addEventListener('change', () => {
    const value = input.valueAsNumber;
    if (Number.isFinite(value)) give(value);
    else notNumber();
  });
  return input;
}

/** The control for `setting`, as its declaration says, which gives the user's value to `give`. */
function control(
  setting: SettingInfo,
  give: Give,
  notNumber: () => void,
): HTMLInputElement | HTMLSelectElement {
  const { declaration, labels, value } = setting;
  if (declaration.enum !== undefined) return choice(declaration.enum, labels, value, give);
  if (declaration.type === 'number' || declaration.type === 'integer') {
    return numeric(setting, give, notNumber);
  }
  const input = document.createElement('input');
  if (declaration.type === 'boolean') {
    input.type = 'checkbox';
    input.checked = value === true;
    input.addEventListener('change', () => {
      give(input.checked);
    });
  } else {
    input.type = 'text';
    input.value = String(value);
    input.addEventListener('change', () => {
      give(input.value);
    });
  }
  return input;
}

/** Every setting of the desk, by module, each with a control from its declaration. */
export class SettingsList {
  readonly element = document.createElement('div');
  readonly #desk: DeskSettings;
  readonly #strings: OwnStrings;

  /** The settings of `desk`, their rows in `strings`. */
  constructor(desk: DeskSettings, strings: OwnStrings) {
    this.#desk = desk;
    this.#strings = strings;
  }

  /** Lists every setting again. */
  async list(): Promise<void> {
    const settings = await this.#desk.list();
    const drawn = sections(
      settings,
      ({ module }) => module,
      (setting) => this.#row(setting),
    );
    redraw(this.element, drawn);
  }

  /** Shows `setting`'s new value, or where it comes from now. */
  show(setting: SettingInfo): void {
    const rows = this.element.querySelectorAll<HTMLElement>('.q-settings-row');
    const old = [...rows].find((shown) => shown.dataset['id'] === setting.id);
    if (old !== undefined) replace(old, this.#row(setting));
  }

  #row(setting: SettingInfo): HTMLElement {
    // A value the user has already changes nothing, so no new row clears what went wrong.
    const give = (value: SettingValue | null): void => {
      this.#desk.set(setting.id, value).then(
        () => {
          shown.problem('');
        },
        (error: unknown) => {
          shown.problem(problemOf(error));
        },
      );
    };
    const notNumber = (): void => {
      shown.problem(this.#strings.text('notNumber'));
    };
    const { declaration, id, name, from, locked } = setting;
    const shown = row(
      {
        id,
        key: `setting-${id}`,
        title: declaration.title ?? name,
        about: declaration.description,
        control: control(setting, give, notNumber),
        from,
        locked,
        reset: () => {
          give(null);
        },
      },
      this.#strings,
    );
    return shown.element;
  }
}
