using System;
using System.IO;

namespace WerkTizen
{
    internal static class HostLog
    {
        private static readonly object Gate = new object();
        private static string _path;

        public static void Start(string dataDir)
        {
            Directory.CreateDirectory(dataDir);
            _path = Path.Combine(dataDir, "host.log");
            string prev = Path.Combine(dataDir, "host.last.log");
            try
            {
                if (File.Exists(_path)) File.Copy(_path, prev, true);
                File.WriteAllText(_path, string.Empty);
            }
            catch { }
        }

        public static void Write(string line)
        {
            string entry = $"[{DateTime.UtcNow:HH:mm:ss.fff}] {line}\n";
            Console.Write(entry);
            if (_path == null) return;
            lock (Gate)
            {
                try { File.AppendAllText(_path, entry); } catch { }
            }
        }
    }
}
