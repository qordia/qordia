// A native app for `pnpm test:native`, which knows nothing of Qordia. It adds a line of JSON to `said.txt`
// beside it as it starts, with its arguments, its folder and whether it was told of the desk's bridge, and
// another as it is asked to close. With `/stub` it starts itself again and ends at once, as launchers do.
// With `/unsaved` it does not close.
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Linq;
using System.Threading;
using System.Web.Script.Serialization;
using System.Windows.Forms;

static class App {
  static readonly string Self = Process.GetCurrentProcess().MainModule.FileName;

  static void Say(string what, object said) {
    var line = new Dictionary<string, object> {
      { "pid", Process.GetCurrentProcess().Id }, { "what", what }, { "said", said },
    };
    var file = Path.Combine(Path.GetDirectoryName(Self), "said.txt");
    // Several of it say something at once as the desk ends.
    using (var turn = new Mutex(false, "qordia-native-test")) {
      turn.WaitOne();
      File.AppendAllText(file, new JavaScriptSerializer().Serialize(line) + "\n");
      turn.ReleaseMutex();
    }
  }

  [STAThread]
  static void Main(string[] args) {
    if (args.Contains("/stub")) {
      Process.Start(new ProcessStartInfo(Self, "/started-by-stub") { UseShellExecute = false });
      return;
    }
    var window = new Form { Text = "Native test" };
    window.Shown += (_, e) => Say("started", new Dictionary<string, object> {
      { "args", args }, { "folder", Environment.CurrentDirectory },
      { "bridge", Environment.GetEnvironmentVariable("QORDIA_BRIDGE_URL") != null },
    });
    window.FormClosing += (_, e) => {
      e.Cancel = args.Contains("/unsaved");
      Say("asked to close", e.CloseReason.ToString());
    };
    Application.Run(window);
  }
}
