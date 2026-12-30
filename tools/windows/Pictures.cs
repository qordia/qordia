// The rest of `Pointer.cs`: what it finds in pictures of the screen, taken again and again.
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Drawing;
using System.Threading;
using System.Threading.Tasks;

public static partial class Pointer {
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

  // Clicks what is at a place, and answers the colours that the middle of the window has, from just before
  // that until `ms` after it, in their order, each with how many ms after the click it came.
  public static string Click(uint pid, string title, int left, int top, int ms) {
    Rect seen = See(Find(pid, title));
    int x = (seen.Left + seen.Right) / 2, y = (seen.Top + seen.Bottom) / 2;
    var found = new List<string>();
    string last = null;
    To(left, top);
    Thread.Sleep(80);
    var watch = new Stopwatch();
    using (var picture = new Bitmap(1, 1))
    using (var graphics = Graphics.FromImage(picture)) {
      do {
        graphics.CopyFromScreen(x, y, 0, 0, picture.Size);
        string colour = ColorTranslator.ToHtml(picture.GetPixel(0, 0)).ToLower();
        if (colour != last) found.Add(colour + "@" + watch.ElapsedMilliseconds);
        last = colour;
        if (watch.IsRunning) continue;
        Button(0x0002);
        Button(0x0004);
        watch.Start();
      } while (watch.ElapsedMilliseconds < ms);
    }
    return string.Join(" ", found);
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
