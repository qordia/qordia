// A window's own pixels, which Windows draws for it even over Remote Desktop, where a capture of
// the screen comes back blank.
import { poll } from './devtools.mjs';
import { powershell } from './launch.mjs';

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
 * Waits until the window titled `title` of the process `pid` shows `colour`, as `#rrggbb`, in its
 * middle and `down` pixels down. Its title bar is 10 pixels down.
 * @param {number} pid
 * @param {string} title a fixed title, with no quote in it
 * @param {number} down
 * @param {string} colour
 */
export async function windowShows(pid, title, down, colour) {
  const read = `${WINDOW}[QordiaWindow]::Colour(${String(pid)}, '${title}', ${String(down)})`;
  const shown = () => Promise.resolve(powershell(read).trim() === colour || undefined);
  // Each read starts PowerShell, which may take seconds on a busy computer.
  await poll(shown, 30_000, `\`${title}\` did not show ${colour} ${String(down)} pixels down`);
}
