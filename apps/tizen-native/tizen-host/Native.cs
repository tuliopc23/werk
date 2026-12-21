using System;
using System.IO;
using System.Runtime.InteropServices;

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
        private static extern IntPtr write(int fd, byte[] buffer, IntPtr count);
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
        }

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        private delegate void PlayFn(IntPtr url, int startMs);
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        private delegate void SimpleFn();
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        private delegate void SoundFn(int id);

        [StructLayout(LayoutKind.Sequential)]
        private struct Host
        {
            public IntPtr Play;
            public IntPtr Stop;
            public IntPtr Exit;
            public IntPtr Sound;
        }

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        private delegate int StartFn(ref Config config, ref Host host);
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        private delegate void VideoEndedFn(IntPtr error);

        private readonly StartFn _start;
        private readonly SimpleFn _pause;
        private readonly SimpleFn _resume;
        private readonly VideoEndedFn _videoEnded;
        // Held so the collector keeps what the library calls.
        private PlayFn _play;
        private SimpleFn _stop;
        private SimpleFn _exit;
        private SoundFn _sound;

        public string LoadedBy { get; }

        public Native(string path)
        {
            IntPtr library = IntPtr.Zero;
            int fd = syscall(SysMemfdCreateArm, "libwerk_tizen.so", MfdCloexec);
            if (fd >= 0)
            {
                byte[] bytes = File.ReadAllBytes(path);
                if (write(fd, bytes, (IntPtr)bytes.Length).ToInt64() == bytes.Length)
                    library = dlopen($"/proc/self/fd/{fd}", RtldNow);
                if (library != IntPtr.Zero) LoadedBy = "memfd";
            }
            if (library == IntPtr.Zero)
            {
                library = dlopen(path, RtldNow);
                LoadedBy = "dlopen";
            }
            if (library == IntPtr.Zero)
            {
                IntPtr error = dlerror();
                throw new InvalidOperationException(
                    "the app's library didn't load: " + (error == IntPtr.Zero ? "unknown" : Marshal.PtrToStringAnsi(error)));
            }
            _start = Find<StartFn>(library, "werk_start");
            _pause = Find<SimpleFn>(library, "werk_pause");
            _resume = Find<SimpleFn>(library, "werk_resume");
            _videoEnded = Find<VideoEndedFn>(library, "werk_video_ended");
        }

        private static T Find<T>(IntPtr library, string name) where T : Delegate
        {
            IntPtr symbol = dlsym(library, name);
            if (symbol == IntPtr.Zero) throw new MissingMethodException("the app's library has no " + name);
            return Marshal.GetDelegateForFunctionPointer<T>(symbol);
        }

        public bool Start(
            string dataDir, string resDir, string deviceId, string model, int width, int height, bool inspectable,
            Action<string, int> play, Action stop, Action exit, Action<byte> sound)
        {
            _play = (url, startMs) => play(Marshal.PtrToStringAnsi(url), startMs);
            _stop = () => stop();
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
            };
            var host = new Host
            {
                Play = Marshal.GetFunctionPointerForDelegate(_play),
                Stop = Marshal.GetFunctionPointerForDelegate(_stop),
                Exit = Marshal.GetFunctionPointerForDelegate(_exit),
                Sound = Marshal.GetFunctionPointerForDelegate(_sound),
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

        public void VideoEnded(string error)
        {
            IntPtr text = Marshal.StringToHGlobalAnsi(error ?? "");
            try { _videoEnded(text); }
            finally { Marshal.FreeHGlobal(text); }
        }
    }
}
