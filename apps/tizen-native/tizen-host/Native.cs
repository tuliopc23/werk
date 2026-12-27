using System;
using System.IO;
using System.Runtime.InteropServices;
using System.Text;

namespace WerkTizen
{
    /// The app itself, in libwerk_tizen.so. Tizen 4 and 5 don't load a library
    /// from a sideloaded app's folder, so it is copied into memory and loaded
    /// from there; later versions load the file.
    internal sealed class Native
    {
        private const int SysMemfdCreateArm = 385;
        private const uint MfdCloexec = 0x0001;
        private const int RtldNow = 2;

        [DllImport("libc.so.6", SetLastError = true)]
        private static extern int syscall(int number, string name, uint flags);
        [DllImport("libc.so.6", SetLastError = true)]
        private static extern IntPtr write(int fd, IntPtr buffer, IntPtr count);
        [DllImport("libc.so.6", SetLastError = true)]
        private static extern int close(int fd);
        [DllImport("libdl.so.2")]
        private static extern IntPtr dlopen(string filename, int flags);
        [DllImport("libdl.so.2")]
        private static extern IntPtr dlsym(IntPtr handle, string symbol);
        [DllImport("libdl.so.2")]
        private static extern IntPtr dlerror();

        [StructLayout(LayoutKind.Sequential)]
        private struct Config
        {
            public IntPtr DataDir;
            public IntPtr ResDir;
            public IntPtr DeviceId;
            public IntPtr Model;
            public int Width;
            public int Height;
            public int Inspectable;
            public int Tizen;
        }

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        private delegate void PlayerFn(int kind, long number, IntPtr text);
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        private delegate void SimpleFn();
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        private delegate void SoundFn(int id);
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        private delegate void KeyboardFn(IntPtr text);
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        private delegate void TextFn(IntPtr text);
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        private delegate int CheckFn();

        [StructLayout(LayoutKind.Sequential)]
        private struct Host
        {
            public IntPtr Player;
            public IntPtr Exit;
            public IntPtr Sound;
            public IntPtr Keyboard;
        }

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        private delegate int StartFn(ref Config config, ref Host host);
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        private delegate void PlayerEventFn(int kind, long a, long b, IntPtr text);

        private readonly StartFn _start;
        private readonly SimpleFn _pause;
        private readonly SimpleFn _resume;
        private readonly PlayerEventFn _playerEvent;
        private readonly TextFn _textEntered;
        // Held so the collector keeps what the library calls.
        private PlayerFn _player;
        private SimpleFn _exit;
        private SoundFn _sound;
        private KeyboardFn _keyboard;

        public string LoadedBy { get; private set; }

        public Native(string path)
        {
            Func<string, IntPtr> find = Open(path);
            _start = Find<StartFn>(find, "werk_start");
            _pause = Find<SimpleFn>(find, "werk_pause");
            _resume = Find<SimpleFn>(find, "werk_resume");
            _playerEvent = Find<PlayerEventFn>(find, "werk_player_event");
            _textEntered = Find<TextFn>(find, "werk_text_entered");
        }

        private static bool WriteAll(int fd, string path)
        {
            const int Eintr = 4;
            byte[] chunk = new byte[65536];
            var handle = GCHandle.Alloc(chunk, GCHandleType.Pinned);
            try
            {
                IntPtr basePtr = handle.AddrOfPinnedObject();
                using var stream = File.OpenRead(path);
                int read;
                while ((read = stream.Read(chunk, 0, chunk.Length)) > 0)
                {
                    int offset = 0;
                    while (offset < read)
                    {
                        long n = write(fd, IntPtr.Add(basePtr, offset), (IntPtr)(read - offset)).ToInt64();
                        if (n < 0)
                        {
                            if (Marshal.GetLastWin32Error() == Eintr) continue;
                            return false;
                        }
                        if (n == 0) return false;
                        offset += (int)n;
                    }
                }
                return true;
            }
            finally { handle.Free(); }
        }

        /// Three ways in, tried in turn, as TVs differ in what they allow: from a
        /// memory file, linked by the app itself, and from the file.
        private Func<string, IntPtr> Open(string path)
        {
            var refused = new StringBuilder();
            int fd = syscall(SysMemfdCreateArm, "libwerk_tizen.so", MfdCloexec);
            if (fd >= 0)
            {
                try
                {
                    if (WriteAll(fd, path))
                    {
                        IntPtr library = dlopen($"/proc/self/fd/{fd}", RtldNow);
                        if (library != IntPtr.Zero)
                        {
                            LoadedBy = "memfd";
                            return name => dlsym(library, name);
                        }
                        refused.Append("memfd: ").Append(LastError()).Append("; ");
                    }
                    else refused.Append("memfd: errno ").Append(Marshal.GetLastWin32Error()).Append("; ");
                }
                finally { close(fd); }
            }
            else refused.Append("memfd: errno ").Append(Marshal.GetLastWin32Error()).Append("; ");

            try
            {
                byte[] bytes = File.ReadAllBytes(path);
                Func<string, IntPtr> find = ElfLoader.Load(bytes);
                if (Find<CheckFn>(find, "werk_selfcheck")() != 0)
                    throw new InvalidOperationException("its self-check failed");
                LoadedBy = "own loader";
                return find;
            }
            catch (Exception e)
            {
                refused.Append("own loader: ").Append(e.Message).Append("; ");
            }

            IntPtr file = dlopen(path, RtldNow);
            if (file != IntPtr.Zero)
            {
                LoadedBy = "dlopen";
                return name => dlsym(file, name);
            }
            refused.Append("dlopen: ").Append(LastError());
            throw new InvalidOperationException("the app's library didn't load. " + refused);
        }

        private static string LastError()
        {
            IntPtr error = dlerror();
            return error == IntPtr.Zero ? "unknown" : Marshal.PtrToStringAnsi(error);
        }

        private static T Find<T>(Func<string, IntPtr> find, string name) where T : Delegate
        {
            IntPtr symbol = find(name);
            if (symbol == IntPtr.Zero) throw new MissingMethodException("the app's library has no " + name);
            return Marshal.GetDelegateForFunctionPointer<T>(symbol);
        }

        public bool Start(
            string dataDir, string resDir, string deviceId, string model, int width, int height, bool inspectable, int tizen,
            Action<int, long, string> player, Action exit, Action<byte> sound, Action<string, string> keyboard)
        {
            _keyboard = text =>
            {
                string[] asked = Utf8(text).Split(new[] { '\n' }, 2);
                keyboard(asked.Length > 1 ? asked[1] : "", asked[0]);
            };
            _player = (kind, number, text) => player(kind, number, Utf8(text));
            _exit = () => exit();
            _sound = id => sound((byte)id);
            var config = new Config
            {
                DataDir = Marshal.StringToHGlobalAnsi(dataDir),
                ResDir = Marshal.StringToHGlobalAnsi(resDir),
                DeviceId = Marshal.StringToHGlobalAnsi(deviceId),
                Model = Marshal.StringToHGlobalAnsi(model),
                Width = width,
                Height = height,
                Inspectable = inspectable ? 1 : 0,
                Tizen = tizen,
            };
            var host = new Host
            {
                Player = Marshal.GetFunctionPointerForDelegate(_player),
                Exit = Marshal.GetFunctionPointerForDelegate(_exit),
                Sound = Marshal.GetFunctionPointerForDelegate(_sound),
                Keyboard = Marshal.GetFunctionPointerForDelegate(_keyboard),
            };
            try
            {
                return _start(ref config, ref host) == 0;
            }
            finally
            {
                Marshal.FreeHGlobal(config.DataDir);
                Marshal.FreeHGlobal(config.ResDir);
                Marshal.FreeHGlobal(config.DeviceId);
                Marshal.FreeHGlobal(config.Model);
            }
        }

        public void Pause() => _pause();

        public void Resume() => _resume();

        public void PlayerEvent(int kind, long a = 0, long b = 0, string text = "")
        {
            IntPtr detail = Marshal.StringToHGlobalAnsi(text);
            try { _playerEvent(kind, a, b, detail); }
            finally { Marshal.FreeHGlobal(detail); }
        }

        /// Text goes to the library as UTF-8, which may hold any language.
        public void TextEntered(string text)
        {
            byte[] bytes = System.Text.Encoding.UTF8.GetBytes(text + "\0");
            IntPtr held = Marshal.AllocHGlobal(bytes.Length);
            try
            {
                Marshal.Copy(bytes, 0, held, bytes.Length);
                _textEntered(held);
            }
            finally { Marshal.FreeHGlobal(held); }
        }

        private static string Utf8(IntPtr text)
        {
            if (text == IntPtr.Zero) return "";
            int length = 0;
            while (Marshal.ReadByte(text, length) != 0) length++;
            var bytes = new byte[length];
            Marshal.Copy(text, bytes, 0, length);
            return System.Text.Encoding.UTF8.GetString(bytes);
        }
    }
}
