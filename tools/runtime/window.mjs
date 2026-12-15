// A window's own pixels, which Windows draws for it even over Remote Desktop, where a capture of
// the screen comes back blank, whether it is maximised, clicks in its page and on the buttons of a
// dialog, and what Windows tells it when the user logs off.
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

  static IntPtr Find(uint pid, string title) {
    IntPtr found = IntPtr.Zero;
    EnumWindows((window, data) => {
      uint owner;
      GetWindowThreadProcessId(window, out owner);
      var text = new StringBuilder(256);
      GetWindowText(window, text, text.Capacity);
      if (owner != pid || !IsWindowVisible(window) || text.ToString() != title) return true;
      found = window;
      return false;
    }, IntPtr.Zero);
    return found;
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
    IntPtr page = Child(Find(pid, title), window => {
      var name = new StringBuilder(256);
      GetClassName(window, name, name.Capacity);
      return name.ToString() == "Chrome_RenderWidgetHostHWND";
    });
    // WM_LBUTTONDOWN, then WM_LBUTTONUP, 20 pixels from its corner.
    var at = new IntPtr(20 << 16 | 20);
    return page != IntPtr.Zero && PostMessage(page, 0x0201, new IntPtr(1), at) && PostMessage(page, 0x0202, IntPtr.Zero, at);
  }

  // Presses the button of the dialog that says \`text\`. False with no such dialog or button.
  public static bool Press(uint pid, string title, string text) {
    IntPtr button = Child(Find(pid, title), window => {
      var says = new StringBuilder(256);
      GetWindowText(window, says, says.Capacity);
      return says.ToString() == text;
    });
    // BM_CLICK.
    return button != IntPtr.Zero && PostMessage(button, 0x00F5, IntPtr.Zero, IntPtr.Zero);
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
  const args = [String(pid), `'${title}'`, ...rest].join(', ');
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
 * Waits until the window titled `title` of the process `pid` is `state`.
 * @param {number} pid
 * @param {string} title a fixed title, with no quote in it
 * @param {'maximised' | 'minimised'} state
 */
export async function windowIs(pid, title, state) {
  await until(() => ask('State', pid, title), state, 30_000, `\`${title}\` is not ${state}`);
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
