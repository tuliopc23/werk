using System;
using System.IO;
using System.Runtime.InteropServices;
[UnmanagedFunctionPointer(CallingConvention.Cdecl)] delegate int Check();
class P {
  static int Main(string[] a) {
    var find = WerkTizen.ElfLoader.Load(File.ReadAllBytes(a[0]));
    foreach (var n in new[]{"werk_start","werk_pause","werk_resume","werk_player_event","werk_text_entered"})
      if (find(n) == IntPtr.Zero) { Console.WriteLine("missing " + n); return 1; }
    int r = Marshal.GetDelegateForFunctionPointer<Check>(find("werk_selfcheck"))();
    Console.WriteLine("selfcheck " + r);
    return r;
  }
}
