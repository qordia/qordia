// A window's own pixels, which Windows draws for it even over Remote Desktop, where a capture of
// the screen comes back blank, whether it is maximised or has the keyboard, clicks in its page and on
// the buttons of a dialog, the menu of the tray, its own menu, and what Windows tells it when the user
// logs off.
import { poll } from './devtools.mjs';
import { heldPowershell, powershell } from './programs.mjs';

const WINDOW = `
Add-Type -ReferencedAssemblies System.Drawing -TypeDefinition @'
using System;
using System.Drawing;
using System.Runtime.InteropServices;
using System.Text;

public static class QordiaWindow {
  delegate bool Each(IntPtr window, IntPtr data);
  struct Rect { public int Left, Top, Right, Bottom; }
  [DllImport("user32.dll")] static extern bool EnumWindows(Each each, IntPtr data);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr window, out uint pid);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)]
  static extern int GetWindowText(IntPtr window, StringBuilder text, int size);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr window);
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr window, out Rect rect);
  [DllImport("user32.dll")] static extern bool PrintWindow(IntPtr window, IntPtr dc, uint flags);
  [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr window, Each each, IntPtr data);
  [DllImport("user32.dll")] static extern bool ShowWindowAsync(IntPtr window, int command);
  [DllImport("user32.dll")] static extern bool IsIconic(IntPtr window);
  [DllImport("user32.dll")] static extern bool IsZoomed(IntPtr window);
  [DllImport("user32.dll")]
  static extern bool PostMessage(IntPtr window, uint message, IntPtr wide, IntPtr lower);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)]
  static extern int GetClassName(IntPtr window, StringBuilder name, int size);
  [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")]
  static extern IntPtr SendMessage(IntPtr window, uint message, IntPtr wide, IntPtr lower);
  [DllImport("user32.dll")] static extern IntPtr GetSystemMenu(IntPtr window, bool revert);
  [DllImport("user32.dll")] static extern int GetMenuItemCount(IntPtr menu);
  [DllImport("user32.dll")] static extern IntPtr GetSubMenu(IntPtr menu, int at);
  [DllImport("user32.dll")] static extern uint GetMenuItemID(IntPtr menu, int at);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)]
  static extern int GetMenuString(IntPtr menu, uint at, StringBuilder text, int size, uint by);

  // The first window of the process that \`picks\` takes, or zero.
  static IntPtr First(uint pid, Func<IntPtr, bool> picks) {
    IntPtr found = IntPtr.Zero;
    EnumWindows((window, data) => {
      uint owner;
      GetWindowThreadProcessId(window, out owner);
      if (owner == pid && picks(window)) found = window;
      return found == IntPtr.Zero;
    }, IntPtr.Zero);
    return found;
  }

  static IntPtr Find(uint pid, string title) {
    return First(pid, window => IsWindowVisible(window) && Text(window) == title);
  }

  static string Text(IntPtr window) {
    var text = new StringBuilder(256);
    GetWindowText(window, text, text.Capacity);
    return text.ToString();
  }

  static string Class(IntPtr window) {
    var name = new StringBuilder(256);
    GetClassName(window, name, name.Capacity);
    return name.ToString();
  }

  // The first window within \`parent\` that \`picks\` takes, or zero. With no parent, none.
  static IntPtr Child(IntPtr parent, Func<IntPtr, bool> picks) {
    IntPtr found = IntPtr.Zero;
    if (parent == IntPtr.Zero) return found;
    EnumChildWindows(parent, (window, data) => {
      if (picks(window)) found = window;
      return found == IntPtr.Zero;
    }, IntPtr.Zero);
    return found;
  }

  // Maximises the window, or minimises it.
  public static void Show(uint pid, string title, bool maximised) {
    // SW_MAXIMIZE or SW_MINIMIZE.
    ShowWindowAsync(Find(pid, title), maximised ? 3 : 6);
  }

  // Whether the window is "maximised" or "minimised", or "" if neither.
  public static string State(uint pid, string title) {
    IntPtr window = Find(pid, title);
    return IsIconic(window) ? "minimised" : IsZoomed(window) ? "maximised" : "";
  }

  // Clicks in the page of the window. False with no such window.
  public static bool Click(uint pid, string title) {
    IntPtr page = Child(Find(pid, title), window => Class(window) == "Chrome_RenderWidgetHostHWND");
    // WM_LBUTTONDOWN, then WM_LBUTTONUP, 20 pixels from its corner.
    var at = new IntPtr(20 << 16 | 20);
    return page != IntPtr.Zero && PostMessage(page, 0x0201, new IntPtr(1), at) && PostMessage(page, 0x0202, IntPtr.Zero, at);
  }

  // Presses the button of the dialog that says \`text\`. False with no such dialog or button.
  public static bool Press(uint pid, string title, string text) {
    IntPtr button = Child(Find(pid, title), window => Text(window) == text);
    // BM_CLICK.
    return button != IntPtr.Zero && PostMessage(button, 0x00F5, IntPtr.Zero, IntPtr.Zero);
  }

  // Closes the window, as its close button does. False with no such window.
  public static bool Close(uint pid, string title) {
    IntPtr window = Find(pid, title);
    // WM_CLOSE.
    return window != IntPtr.Zero && PostMessage(window, 0x0010, IntPtr.Zero, IntPtr.Zero);
  }

  // Whether the window has the keyboard, or "" with no such window in sight.
  public static string Keyboard(uint pid, string title) {
    IntPtr window = Find(pid, title);
    return window == IntPtr.Zero ? "" : (window == GetForegroundWindow()).ToString();
  }

  // The window of the desk's icon in the tray, which its menu belongs to.
  static IntPtr Tray(uint pid) {
    return First(pid, window => Class(window) == "tray_icon_app");
  }

  // Opens the menu of the tray, as a right click on the icon does.
  public static bool OpenTray(uint pid) {
    // The icon's own message, with WM_RBUTTONUP.
    return PostMessage(Tray(pid), 6002, IntPtr.Zero, new IntPtr(0x0205));
  }

  // The items of the open menu of the tray, a line each, with the menus each is in before it.
  public static string Menu(uint pid) {
    var items = new StringBuilder();
    Walk(OpenMenu(pid), "", (item, id) => items.AppendLine(item));
    return items.ToString();
  }

  // Picks the item of the open menu of the tray. False with no such item.
  public static bool Pick(uint pid, string picked) {
    var found = false;
    Walk(OpenMenu(pid), "", (item, id) => {
      if (item != picked) return;
      // WM_CANCELMODE, which closes the menu, then WM_COMMAND.
      found = PostMessage(Tray(pid), 0x001F, IntPtr.Zero, IntPtr.Zero)
        && PostMessage(Tray(pid), 0x0111, new IntPtr(id), IntPtr.Zero);
    });
    return found;
  }

  // Picks the item of the window's own menu, as the user does with Alt+Space. False with no such item.
  public static bool PickIn(uint pid, string title, string picked) {
    IntPtr window = Find(pid, title);
    var found = false;
    if (window == IntPtr.Zero) return found;
    IntPtr menu = GetSystemMenu(window, false);
    // WM_INITMENUPOPUP, for which the desk fills the menu.
    SendMessage(window, 0x0117, menu, IntPtr.Zero);
    Walk(menu, "", (item, id) => {
      // WM_SYSCOMMAND.
      if (item == picked) found = PostMessage(window, 0x0112, new IntPtr(id), IntPtr.Zero);
    });
    return found;
  }

  // The menu that is open, or zero.
  static IntPtr OpenMenu(uint pid) {
    IntPtr window = First(pid, shown => IsWindowVisible(shown) && Class(shown) == "#32768");
    // MN_GETHMENU.
    return window == IntPtr.Zero ? window : SendMessage(window, 0x01E1, IntPtr.Zero, IntPtr.Zero);
  }

  static void Walk(IntPtr menu, string within, Action<string, uint> each) {
    for (int at = 0; at < GetMenuItemCount(menu); at++) {
      var text = new StringBuilder(256);
      // MF_BYPOSITION.
      GetMenuString(menu, (uint)at, text, text.Capacity, 0x0400);
      IntPtr inside = GetSubMenu(menu, at);
      if (inside == IntPtr.Zero) each(within + text, GetMenuItemID(menu, at));
      else Walk(inside, within + text + " > ", each);
    }
  }

  // Tells each window of the process that the user's session ends.
  public static void LogOff(uint pid) {
    EnumWindows((window, data) => {
      uint owner;
      GetWindowThreadProcessId(window, out owner);
      // WM_ENDSESSION, with ENDSESSION_LOGOFF.
      if (owner == pid) PostMessage(window, 0x0016, new IntPtr(1), new IntPtr(unchecked((int)0x80000000)));
      return true;
    }, IntPtr.Zero);
  }

  // The colour of the middle of the window, \`down\` pixels down, as #rrggbb, or "" with no window.
  public static string Colour(uint pid, string title, int down) {
    IntPtr window = Find(pid, title);
    Rect rect;
    if (window == IntPtr.Zero || !GetWindowRect(window, out rect)) return "";
    using (var image = new Bitmap(rect.Right - rect.Left, rect.Bottom - rect.Top)) {
      using (var graphics = Graphics.FromImage(image)) {
        IntPtr dc = graphics.GetHdc();
        // PW_RENDERFULLCONTENT: what DWM shows, title bar included.
        PrintWindow(window, dc, 2);
        graphics.ReleaseHdc(dc);
      }
      Color pixel = image.GetPixel(image.Width / 2, down);
      return string.Format("#{0:x2}{1:x2}{2:x2}", pixel.R, pixel.G, pixel.B);
    }
  }
}
'@
`;

/**
 * What the method `method` of the class above answers about the window titled `title` of the process
 * `pid`.
 * @param {string} method
 * @param {number} pid
 * @param {string} title a fixed title, with no quote in it
 * @param {...string} rest the method's other arguments, as PowerShell has them
 */
function ask(method, pid, title, ...rest) {
  return run(method, pid, `'${title}'`, ...rest);
}

/**
 * What the method `method` of the class above answers about the process `pid`.
 * @param {string} method
 * @param {number} pid
 * @param {...string} rest the method's other arguments, as PowerShell has them
 */
function run(method, pid, ...rest) {
  const args = [String(pid), ...rest].join(', ');
  return powershell(`${WINDOW}[QordiaWindow]::${method}(${args})`).trim();
}

/**
 * Waits up to `timeout` ms until `read` gives `wanted`. Each read starts PowerShell, which may take
 * seconds on a busy computer.
 * @param {() => string} read
 * @param {string} wanted
 * @param {number} timeout
 * @param {string} missing
 */
async function until(read, wanted, timeout, missing) {
  await poll(() => Promise.resolve(read() === wanted || undefined), timeout, missing, 1_000);
}

/**
 * Waits until the window titled `title` of the process `pid` shows `colour`, as `#rrggbb`, in its
 * middle and `down` pixels down. Its title bar is 10 pixels down.
 * @param {number} pid
 * @param {string} title a fixed title, with no quote in it
 * @param {number} down
 * @param {string} colour
 */
export async function windowShows(pid, title, down, colour) {
  const missing = `\`${title}\` did not show ${colour} ${String(down)} pixels down`;
  await until(() => ask('Colour', pid, title, String(down)), colour, 30_000, missing);
}

/**
 * Maximises or minimises the window titled `title` of the process `pid`, as a user would.
 * @param {number} pid
 * @param {string} title a fixed title, with no quote in it
 * @param {'maximised' | 'minimised'} state
 */
export async function show(pid, title, state) {
  ask('Show', pid, title, state === 'maximised' ? '$true' : '$false');
  await windowIs(pid, title, state);
}

/**
 * Waits until the window titled `title` of the process `pid` is `state`, or neither if that is empty.
 * @param {number} pid
 * @param {string} title a fixed title, with no quote in it
 * @param {'maximised' | 'minimised' | ''} state
 */
export async function windowIs(pid, title, state) {
  const missing = `\`${title}\` is not ${state || 'at its own place'}`;
  await until(() => ask('State', pid, title), state, 30_000, missing);
}

/**
 * Clicks in the page of the window titled `title` of the process `pid`, as a user would.
 * @param {number} pid
 * @param {string} title a fixed title, with no quote in it
 */
export function click(pid, title) {
  const clicked = ask('Click', pid, title);
  if (clicked !== 'True') throw new Error(`no window \`${title}\` to click in: ${clicked}`);
}

/**
 * Closes the window titled `title` of the process `pid`, as its close button does.
 * @param {number} pid
 * @param {string} title a fixed title, with no quote in it
 */
export function closeWindow(pid, title) {
  if (ask('Close', pid, title) !== 'True') throw new Error(`no window \`${title}\` to close`);
}

/**
 * Whether the window titled `title` of the process `pid` has the keyboard. It must be in sight.
 * @param {number} pid
 * @param {string} title a fixed title, with no quote in it
 */
export function hasKeyboard(pid, title) {
  const has = ask('Keyboard', pid, title);
  if (has === '') throw new Error(`no window \`${title}\` in sight`);
  return has === 'True';
}

/**
 * The items of the open menu of the desk's icon in the tray, of the process `pid`: each with the menus
 * it is in before it.
 * @param {number} pid
 */
export function trayItems(pid) {
  return run('Menu', pid).split(/\r?\n/).filter(Boolean);
}

/**
 * Opens the menu of the desk's icon in the tray, of the process `pid`, as a right click does, and
 * returns its items.
 * @param {number} pid
 */
export function openTray(pid) {
  run('OpenTray', pid);
  const open = () => {
    const items = trayItems(pid);
    return Promise.resolve(items.length > 0 ? items : undefined);
  };
  return poll(open, 10_000, "the tray's menu did not open");
}

/**
 * Picks `item` of the open menu of the desk's icon in the tray, of the process `pid`.
 * @param {number} pid
 * @param {string} item as `trayItems` gives it, with no quote in it
 */
export function pickInTray(pid, item) {
  if (run('Pick', pid, `'${item}'`) !== 'True') throw new Error(`the tray's menu has no ${item}`);
}

/**
 * Waits until the process `pid` has a window titled `title`, and picks the user channel named `channel`
 * in the window's own menu.
 * @param {number} pid
 * @param {string} title a fixed title, with no quote in it
 * @param {string} channel
 */
export async function pickChannel(pid, title, channel) {
  await pickInMenu(pid, title, `C&hannel > ${channel}`);
}

/**
 * Waits until the process `pid` has a window titled `title`, and picks `item` in the window's own menu.
 * @param {number} pid
 * @param {string} title a fixed title, with no quote in it
 * @param {string} item such as `Sna&p to > chart > &Above it`, with no quote in it
 */
export async function pickInMenu(pid, title, item) {
  const pick = () => ask('PickIn', pid, title, `'${item}'`);
  await until(pick, 'True', 30_000, `no window \`${title}\` has ${item} in its menu`);
}

/**
 * Waits until the process `pid` shows a dialog titled `title`, and presses its button `button`.
 * @param {number} pid
 * @param {string} title a fixed title, with no quote in it
 * @param {string} button
 */
export async function answer(pid, title, button) {
  const press = () => ask('Press', pid, title, `'${button}'`);
  await until(press, 'True', 60_000, `no dialog \`${title}\` asked`);
}

/**
 * Tells the process `pid` that the user logs off, as Windows does. PowerShell takes seconds to start, so
 * `last` runs once it has, just before.
 * @param {number} pid
 * @param {() => Promise<unknown>} last
 */
export async function logOff(pid, last) {
  const script = `${WINDOW}'ready'; [void][Console]::ReadLine(); [QordiaWindow]::LogOff(${String(pid)})`;
  const { go } = await heldPowershell(script);
  await last();
  void go();
}
