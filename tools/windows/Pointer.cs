// Moves the pointer as a user does, says where the user sees windows, and takes pictures of the screen
// meanwhile. `pointer.mjs` runs it. Each public method is one question, whose answer is a line.
using System;
using System.Collections.Generic;
using System.Drawing;
using System.Globalization;
using System.Linq;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;
using System.Threading.Tasks;

public static class Pointer {
  delegate bool Each(IntPtr window, IntPtr data);
  struct Rect { public int Left, Top, Right, Bottom; }
  struct Dot { public int X, Y; }
  [StructLayout(LayoutKind.Sequential)]
  struct Mouse { public int X, Y; public uint Data, Flags, Time; public IntPtr Extra; }
  [StructLayout(LayoutKind.Sequential)]
  struct Key { public ushort Code, Scan; public uint Flags, Time; public IntPtr Extra; }
  [StructLayout(LayoutKind.Explicit)]
  struct Either { [FieldOffset(0)] public Mouse Mouse; [FieldOffset(0)] public Key Key; }
  [StructLayout(LayoutKind.Sequential)]
  struct Input { public uint Type; public Either What; }

  [DllImport("user32.dll")] static extern bool EnumWindows(Each each, IntPtr data);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr window, out uint pid);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)]
  static extern int GetWindowText(IntPtr window, StringBuilder text, int size);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)]
  static extern IntPtr FindWindow(string kind, string title);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr window);
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr window, out Rect rect);
  [DllImport("user32.dll")] static extern bool SetWindowPos(IntPtr window, IntPtr after, int x, int y, int width, int height, uint flags);
  [DllImport("user32.dll")] static extern bool ShowWindowAsync(IntPtr window, int command);
  [DllImport("user32.dll")] static extern bool IsIconic(IntPtr window);
  [DllImport("user32.dll")] static extern bool IsZoomed(IntPtr window);
  [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(Dot at);
  [DllImport("user32.dll")] static extern IntPtr GetAncestor(IntPtr window, uint which);
  [DllImport("user32.dll")] static extern bool GetCursorPos(out Dot at);
  [DllImport("user32.dll")] static extern uint SendInput(uint count, Input[] inputs, int size);
  [DllImport("user32.dll")] static extern int GetSystemMetrics(int which);
  [DllImport("user32.dll")] static extern IntPtr SetThreadDpiAwarenessContext(IntPtr context);
  [DllImport("user32.dll")] static extern uint GetDpiForWindow(IntPtr window);
  [DllImport("dwmapi.dll")]
  static extern int DwmGetWindowAttribute(IntPtr window, int which, out Rect rect, int size);

  static HashSet<Tuple<string, IntPtr>> observed;
  static volatile bool observing;
  static Task observer;

  // Answers each line of the input: the name of a method and what it takes, with tabs between them.
  public static void Serve() {
    Aware();
    string line;
    while ((line = Console.In.ReadLine()) != null) {
      string[] said = line.Split('\t');
      MethodInfo method = typeof(Pointer).GetMethod(said[0]);
      var takes = method.GetParameters().Select((one, at) =>
        Convert.ChangeType(said[at + 1], one.ParameterType, CultureInfo.InvariantCulture));
      try {
        Console.WriteLine(method.Invoke(null, takes.ToArray()));
      } catch (TargetInvocationException error) {
        Console.Error.WriteLine(error.InnerException);
        return;
      }
    }
  }

  // Has the thread count in pixels of the screen, on each screen.
  static void Aware() {
    SetThreadDpiAwarenessContext(new IntPtr(-4));
  }

  static IntPtr Find(uint pid, string title) {
    IntPtr found = Look(pid, title);
    if (found == IntPtr.Zero) throw new Exception("no window " + title);
    return found;
  }

  // The window, or zero while there is none.
  static IntPtr Look(uint pid, string title) {
    IntPtr found = IntPtr.Zero;
    Visit(pid, window => {
      if (found == IntPtr.Zero && Title(window) == title) found = window;
    });
    return found;
  }

  // Shows `see` each window of the process that the user can see.
  static void Visit(uint pid, Action<IntPtr> see) {
    EnumWindows((window, data) => {
      uint owner;
      GetWindowThreadProcessId(window, out owner);
      if (owner == pid && IsWindowVisible(window)) see(window);
      return true;
    }, IntPtr.Zero);
  }

  static string Title(IntPtr window) {
    var text = new StringBuilder(256);
    GetWindowText(window, text, text.Capacity);
    return text.ToString();
  }

  static Rect See(IntPtr window) {
    Rect seen;
    // DWMWA_EXTENDED_FRAME_BOUNDS.
    DwmGetWindowAttribute(window, 9, out seen, 16);
    return seen;
  }

  static string Say(params int[] numbers) {
    return string.Join(" ", numbers);
  }

  // Whether input reaches the desktop, as it does not in a locked or disconnected session.
  public static bool Works() {
    Dot before, after;
    GetCursorPos(out before);
    // Not where a corner of the screens stops it.
    int across = before.X > GetSystemMetrics(76) + 40 ? -40 : 40;
    int down = before.Y > GetSystemMetrics(77) + 40 ? -40 : 40;
    To(before.X + across, before.Y + down);
    Thread.Sleep(50);
    if (!GetCursorPos(out after)) return false;
    To(before.X, before.Y);
    return Math.Abs(after.X - before.X) + Math.Abs(after.Y - before.Y) > 20;
  }

  // The left, top, right and bottom of what the user sees of the window.
  public static string Seen(uint pid, string title) {
    Rect seen = See(Find(pid, title));
    return Say(seen.Left, seen.Top, seen.Right, seen.Bottom);
  }

  // Whether the user sees a window of that title at all.
  public static bool Shows(uint pid, string title) {
    return Look(pid, title) != IntPtr.Zero;
  }

  // Notes each window of the process that shows at any moment from now on, until `Observed`.
  public static void Observe(uint pid) {
    observed = new HashSet<Tuple<string, IntPtr>>();
    observing = true;
    observer = Task.Run(() => {
      // Without a pause, as one may show for a moment only.
      while (observing) Visit(pid, window => observed.Add(Tuple.Create(Title(window), window)));
    });
  }

  // The titles of those, one for each window.
  public static string Observed() {
    observing = false;
    observer.Wait();
    return string.Join("\t", observed.Select(one => one.Item1).OrderBy(title => title));
  }

  public static uint Dpi(uint pid, string title) {
    return GetDpiForWindow(Find(pid, title));
  }

  // The left and top of a screen that is not the primary one, or nothing with one screen.
  public static string Second() {
    var others = System.Windows.Forms.Screen.AllScreens.Where(screen => !screen.Primary);
    return Say(others.Take(1).SelectMany(it => new[] { it.Bounds.X, it.Bounds.Y }).ToArray());
  }

  // Puts the window where the user is to see it, as a program would, and brings it to the front.
  public static string Put(uint pid, string title, int left, int top, int width, int height) {
    IntPtr window = Find(pid, title);
    // Twice, as it gets another size on a screen of another scale.
    for (int time = 0; time < 2; time++) {
      Rect outer, seen = See(window);
      GetWindowRect(window, out outer);
      int border = seen.Left - outer.Left, below = outer.Bottom - seen.Bottom;
      SetWindowPos(window, IntPtr.Zero, left - border, top - (seen.Top - outer.Top),
        width + border + outer.Right - seen.Right, height + below + seen.Top - outer.Top, 0x0010);
      Thread.Sleep(50);
    }
    return Seen(pid, title);
  }

  // Has the window "maximised", "minimised", or at its own place for "", and waits until it is.
  public static string Show(uint pid, string title, string state) {
    // SW_MAXIMIZE, SW_MINIMIZE or SW_RESTORE.
    ShowWindowAsync(Find(pid, title), state == "maximised" ? 3 : state == "minimised" ? 6 : 9);
    return Becomes(pid, title, state);
  }

  // Waits until there is such a window, and it is so.
  public static string Becomes(uint pid, string title, string state) {
    for (int time = 0; time < 600; time++) {
      IntPtr window = Look(pid, title);
      string now = IsIconic(window) ? "minimised" : IsZoomed(window) ? "maximised" : "";
      if (window != IntPtr.Zero && now == state) return state;
      Thread.Sleep(50);
    }
    throw new Exception(title + " is not " + (state == "" ? "at its own place" : state));
  }

  public static bool IsInFront(uint pid, string title) {
    return Find(pid, title) == GetForegroundWindow();
  }

  // Whether the user sees the middle of the window's title bar.
  public static bool IsUncovered(uint pid, string title) {
    IntPtr window = Find(pid, title);
    Rect seen = See(window);
    Dot at = new Dot { X = (seen.Left + seen.Right) / 2, Y = seen.Top + 12 };
    // GA_ROOT.
    return GetAncestor(WindowFromPoint(at), 2) == window;
  }

  static void Send(uint type, Either what) {
    var input = new Input { Type = type, What = what };
    SendInput(1, new[] { input }, Marshal.SizeOf(typeof(Input)));
  }

  static void Button(uint flags) {
    Send(0, new Either { Mouse = new Mouse { Flags = flags } });
  }

  static void Hold(ushort key, bool down) {
    Send(1, new Either { Key = new Key { Code = key, Flags = down ? 0u : 2u } });
  }

  static void To(int x, int y) {
    // Of all screens together: SM_XVIRTUALSCREEN and those after it.
    int left = GetSystemMetrics(76), top = GetSystemMetrics(77);
    int width = GetSystemMetrics(78), height = GetSystemMetrics(79);
    var mouse = new Mouse {
      X = (int)(((x - left) * 65536L + 32768) / width),
      Y = (int)(((y - top) * 65536L + 32768) / height),
      // Moves, to a place, on any screen.
      Flags = 0x0001 | 0x8000 | 0x4000,
    };
    Send(0, new Either { Mouse = mouse });
  }

  // Drags from one place to another by the left button, in `steps` over `ms`. `with` says whether Ctrl is
  // held, and Escape pressed before it lets go. With both, Escape comes once the windows have been still
  // for longer than the desk waits for that, and Ctrl is up, as the two together open the Start menu.
  static void Pull(Dot from, int across, int down, int steps, int ms, string with) {
    To(from.X, from.Y);
    Thread.Sleep(80);
    bool ctrl = with.StartsWith("ctrl"), escape = with.EndsWith("escape");
    if (ctrl) Hold(0x11, true);
    Button(0x0002);
    Thread.Sleep(80);
    var at = from;
    for (int step = 1; step <= steps && IsAt(at); step++) {
      at = new Dot { X = from.X + across * step / steps, Y = from.Y + down * step / steps };
      To(at.X, at.Y);
      Thread.Sleep(ms / steps);
    }
    Thread.Sleep(150);
    if (ctrl && escape) Thread.Sleep(1500);
    bool alone = IsAt(at);
    if (ctrl && escape) Hold(0x11, false);
    if (escape) {
      Press(0x1B);
      Thread.Sleep(80);
    }
    Button(0x0004);
    Thread.Sleep(80);
    if (ctrl && !escape) Hold(0x11, false);
    if (!alone) throw new Exception("somebody else moves the pointer");
    // Until the desk has heard of it.
    Thread.Sleep(300);
  }

  static readonly Dictionary<string, ushort> Codes = new Dictionary<string, ushort> {
    { "alt", 0x12 }, { "ctrl", 0x11 }, { "shift", 0x10 }, { "delete", 0x2E }, { "enter", 0x0D },
    { "left", 0x25 }, { "right", 0x27 }, { "space", 0x20 }, { "tab", 0x09 }, { "f4", 0x73 },
    { "f6", 0x75 }, { "f10", 0x79 },
  };

  // Presses the last of `keys` while the ones before it are down, as in "ctrl shift tab", in the window that
  // has the keyboard. If that opens a menu, `letters` each pick an item of it.
  public static string Type(uint pid, string title, string keys, string letters) {
    if (!IsInFront(pid, title)) throw new Exception(title + " does not have the keyboard");
    // The code of the key of a letter or a digit is that of its capital.
    ushort[] codes = keys.Split(' ').Select(key => Codes.ContainsKey(key) ? Codes[key] : key[0]).ToArray();
    foreach (ushort code in codes) Hold(code, true);
    foreach (ushort code in codes.Reverse()) Hold(code, false);
    foreach (char letter in letters) {
      Thread.Sleep(300);
      if (FindWindow("#32768", null) == IntPtr.Zero) throw new Exception("no menu is open for " + letter);
      Press(letter);
    }
    Thread.Sleep(700);
    if (FindWindow("#32768", null) != IntPtr.Zero) throw new Exception("a menu is still open");
    return keys;
  }

  static void Press(ushort key) {
    Hold(key, true);
    Hold(key, false);
  }

  // Whether the pointer is there, or soon, as it moves a little after it is told to.
  static bool IsAt(Dot wanted) {
    for (int time = 0; time < 20; time++) {
      Dot at;
      GetCursorPos(out at);
      if (Math.Abs(at.X - wanted.X) + Math.Abs(at.Y - wanted.Y) < 4) return true;
      Thread.Sleep(5);
    }
    return false;
  }

  static Dot Grip(IntPtr window, string part) {
    Rect seen = See(window);
    int middle = (seen.Top + seen.Bottom) / 2;
    switch (part) {
      // Just outside of it, where its border takes the pointer.
      case "left": return new Dot { X = seen.Left - 3, Y = middle };
      case "right": return new Dot { X = seen.Right + 2, Y = middle };
      // Between its icon and its buttons, which are close in a narrow one.
      default: return new Dot { X = seen.Left + (int)GetDpiForWindow(window) * 45 / 96, Y = seen.Top + 12 };
    }
  }

  // Drags the window by its `title`, or its `left` or `right` edge.
  public static string Drag(uint pid, string title, string part, int across, int down, string with) {
    IntPtr window = Find(pid, title);
    SetWindowPos(window, IntPtr.Zero, 0, 0, 0, 0, 0x0013);
    Pull(Grip(window, part), across, down, 12, 250, with);
    return Seen(pid, title);
  }

  // Drags whatever is at a place to another one over `ms`.
  public static string Go(int left, int top, int toLeft, int toTop, string with, int ms) {
    Pull(new Dot { X = left, Y = top }, toLeft - left, toTop - top, 12, ms, with);
    return with;
  }

  // Drags the window there and back by its title over `ms`, and takes a picture meanwhile, again and
  // again, of one row of the screen, where windows of the colours `first` and `second` take turns.
  // Answers how many pictures it took, and the most pixels between two windows and the fewest windows
  // in any.
  public static string Watch(uint pid, string title, int across, int row, int ms, string first, string second) {
    Dot from = Grip(Find(pid, title), "title");
    var pull = Task.Factory.StartNew(() => {
      Aware();
      Pull(from, across, 0, ms / 32, ms / 2, "");
      from.X += across;
      Pull(from, -across, 0, ms / 32, ms / 2, "");
    }, TaskCreationOptions.LongRunning);
    int pictures = 0, apart = 0, fewest = int.MaxValue;
    Color[] windows = { ColorTranslator.FromHtml(first), ColorTranslator.FromHtml(second) };
    int left = GetSystemMetrics(76), width = GetSystemMetrics(78);
    using (var picture = new Bitmap(width, 1))
    using (var graphics = Graphics.FromImage(picture)) {
      while (!pull.IsCompleted) {
        graphics.CopyFromScreen(left, row, 0, 0, picture.Size);
        int count, gap = Gap(picture, windows, out count);
        apart = Math.Max(apart, gap);
        fewest = Math.Min(fewest, count);
        pictures++;
      }
    }
    pull.Wait();
    return Say(pictures, apart, fewest);
  }

  // The longest run of pixels between two of the windows of these colours, which take turns, and how
  // many there are.
  static int Gap(Bitmap picture, Color[] windows, out int count) {
    int last = -1, end = 0, longest = 0;
    count = 0;
    for (int x = 0; x < picture.Width; x++) {
      int at = Array.IndexOf(windows, picture.GetPixel(x, 0));
      if (at < 0) continue;
      if (last >= 0) longest = Math.Max(longest, x - end - 1);
      if (at != last) count++;
      last = at;
      end = x;
    }
    return longest;
  }
}
