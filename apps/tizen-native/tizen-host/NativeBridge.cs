using System;
using System.IO;
using System.Runtime.InteropServices;

namespace WerkTizen
{
    internal enum WerkKey : int
    {
        Up = 0, Down = 1, Left = 2, Right = 3, Enter = 4, Back = 5,
        Play = 6, Pause = 7, PlayPause = 8, Stop = 9, FastForward = 10,
        Rewind = 11, ChannelUp = 12, ChannelDown = 13, PreviousChannel = 14,
        Info = 15, Guide = 16, Red = 17, Green = 18, Yellow = 19, Blue = 20, Exit = 21
    }

    internal enum WerkLifecycle : int
    {
        Pause = 0, Resume = 1, LowMemory = 2, Terminate = 3
    }

    [StructLayout(LayoutKind.Sequential)]
    internal struct WerkHostConfig
    {
        public IntPtr DataDir;
        public IntPtr CacheDir;
        public IntPtr ResDir;
        public IntPtr TizenVersion;
        public IntPtr ModelName;
        public IntPtr DeviceId;
        public uint Width;
        public uint Height;
        public float Scale;
    }

    [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
    internal delegate IntPtr GlGetProcAddressFn(IntPtr userData, IntPtr name);
    [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
    [return: MarshalAs(UnmanagedType.I1)]
    internal delegate bool GlBoolFn(IntPtr userData);
    [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
    internal delegate void VoidHostFn(IntPtr userData);
    [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
    internal delegate void SfxPlayFn(IntPtr userData, byte sfxId);
    [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
    internal delegate void PlayerOpenFn(
        IntPtr userData,
        IntPtr url,
        IntPtr userAgent,
        IntPtr cookie,
        int startMs,
        [MarshalAs(UnmanagedType.I1)] bool useBlankSrt);
    [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
    internal delegate void PlayerSetPausedFn(IntPtr userData, [MarshalAs(UnmanagedType.I1)] bool paused);
    [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
    internal delegate void PlayerSeekFn(IntPtr userData, int positionMs);
    [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
    internal delegate void PlayerSetAudioTrackFn(IntPtr userData, int trackIndex);
    [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
    internal delegate void PlayerSetDisplayModeFn(IntPtr userData, byte mode);
    [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
    internal delegate void PlayerSetSpeedFn(IntPtr userData, float rate);

    [StructLayout(LayoutKind.Sequential)]
    internal struct WerkHostCallbacks
    {
        public IntPtr UserData;
        public IntPtr GlGetProcAddress;
        public IntPtr GlMakeCurrent;
        public IntPtr GlSwapBuffers;
        public IntPtr RequestRedraw;
        public IntPtr SfxPlay;
        public IntPtr AppExit;
        public IntPtr PlayerOpen;
        public IntPtr PlayerSetPaused;
        public IntPtr PlayerSeek;
        public IntPtr PlayerSetAudioTrack;
        public IntPtr PlayerSetDisplayMode;
        public IntPtr PlayerSetSpeed;
        public IntPtr PlayerStop;
    }

    /// Loads libwerk_tizen.so via ARMv7 memfd_create (syscall 385) on Tizen 4.0-5.5
    /// so Public-certificate sideloads bypass UEP app-folder dlopen restrictions,
    /// falling back to direct dlopen on Tizen 6+.
    internal sealed class NativeBridge : IDisposable
    {
        private const int SYS_MEMFD_CREATE_ARM = 385;
        private const uint MFD_CLOEXEC = 0x0001;
        private const int RTLD_NOW = 2;

        [DllImport("libc.so.6", SetLastError = true)]
        private static extern int syscall(int number, string name, uint flags);

        [DllImport("libc.so.6", SetLastError = true)]
        private static extern IntPtr write(int fd, byte[] buf, IntPtr count);

        [DllImport("libdl.so.2")]
        private static extern IntPtr dlopen(string filename, int flags);

        [DllImport("libdl.so.2")]
        private static extern IntPtr dlsym(IntPtr handle, string symbol);

        [DllImport("libdl.so.2")]
        private static extern IntPtr dlerror();

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        private delegate IntPtr WerkInitFn(ref WerkHostConfig cfg, ref WerkHostCallbacks cbs);
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        private delegate void WerkResizeFn(IntPtr app, uint w, uint h, float scale);
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        private delegate void WerkRenderFn(IntPtr app);
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        private delegate void WerkOnKeyFn(IntPtr app, WerkKey key, [MarshalAs(UnmanagedType.I1)] bool pressed);
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        private delegate void WerkPlayerTickFn(IntPtr app, int positionMs, int durationMs);
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        private delegate void WerkPlayerErrorFn(IntPtr app, IntPtr errorMsg);
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        private delegate void WerkLifecycleFn(IntPtr app, WerkLifecycle ev);
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        private delegate void WerkDestroyFn(IntPtr app);

        private readonly IntPtr _libHandle;
        private IntPtr _appHandle;
        private readonly WerkInitFn _init;
        private readonly WerkResizeFn _resize;
        private readonly WerkRenderFn _render;
        private readonly WerkOnKeyFn _onKey;
        private readonly WerkPlayerTickFn _playerTick;
        private readonly WerkPlayerErrorFn _playerError;
        private readonly WerkLifecycleFn _lifecycle;
        private readonly WerkDestroyFn _destroy;

        public string LoadedBy { get; }

        public NativeBridge(string soPath)
        {
            byte[] bytes = File.ReadAllBytes(soPath);
            int fd = syscall(SYS_MEMFD_CREATE_ARM, "libwerk_tizen.so", MFD_CLOEXEC);
            if (fd >= 0)
            {
                write(fd, bytes, (IntPtr)bytes.Length);
                _libHandle = dlopen($"/proc/self/fd/{fd}", RTLD_NOW);
                if (_libHandle != IntPtr.Zero) LoadedBy = "memfd(385)";
            }

            if (_libHandle == IntPtr.Zero)
            {
                _libHandle = dlopen(soPath, RTLD_NOW);
                if (_libHandle != IntPtr.Zero) LoadedBy = "dlopen";
            }

            if (_libHandle == IntPtr.Zero)
            {
                IntPtr errPtr = dlerror();
                string err = errPtr != IntPtr.Zero ? Marshal.PtrToStringAnsi(errPtr) : "unknown dlopen error";
                throw new InvalidOperationException($"Failed to load libwerk_tizen.so: {err}");
            }

            _init = Resolve<WerkInitFn>("werk_init");
            _resize = Resolve<WerkResizeFn>("werk_resize");
            _render = Resolve<WerkRenderFn>("werk_render_frame");
            _onKey = Resolve<WerkOnKeyFn>("werk_on_key");
            _playerTick = Resolve<WerkPlayerTickFn>("werk_player_tick");
            _playerError = Resolve<WerkPlayerErrorFn>("werk_player_error");
            _lifecycle = Resolve<WerkLifecycleFn>("werk_lifecycle");
            _destroy = Resolve<WerkDestroyFn>("werk_destroy");
        }

        private T Resolve<T>(string symbol) where T : Delegate
        {
            IntPtr ptr = dlsym(_libHandle, symbol);
            if (ptr == IntPtr.Zero)
                throw new MissingMethodException($"Missing symbol in libwerk_tizen.so: {symbol}");
            return Marshal.GetDelegateForFunctionPointer<T>(ptr);
        }

        public void Init(
            string dataDir,
            string cacheDir,
            string resDir,
            string tizenVersion,
            string modelName,
            string deviceId,
            uint width,
            uint height,
            float scale,
            ref WerkHostCallbacks callbacks)
        {
            IntPtr pData = Marshal.StringToHGlobalAnsi(dataDir ?? "");
            IntPtr pCache = Marshal.StringToHGlobalAnsi(cacheDir ?? "");
            IntPtr pRes = Marshal.StringToHGlobalAnsi(resDir ?? "");
            IntPtr pVer = Marshal.StringToHGlobalAnsi(tizenVersion ?? "");
            IntPtr pModel = Marshal.StringToHGlobalAnsi(modelName ?? "");
            IntPtr pDev = Marshal.StringToHGlobalAnsi(deviceId ?? "");
            try
            {
                var cfg = new WerkHostConfig
                {
                    DataDir = pData,
                    CacheDir = pCache,
                    ResDir = pRes,
                    TizenVersion = pVer,
                    ModelName = pModel,
                    DeviceId = pDev,
                    Width = width,
                    Height = height,
                    Scale = scale
                };
                _appHandle = _init(ref cfg, ref callbacks);
                if (_appHandle == IntPtr.Zero)
                    throw new InvalidOperationException("werk_init returned null");
            }
            finally
            {
                Marshal.FreeHGlobal(pData);
                Marshal.FreeHGlobal(pCache);
                Marshal.FreeHGlobal(pRes);
                Marshal.FreeHGlobal(pVer);
                Marshal.FreeHGlobal(pModel);
                Marshal.FreeHGlobal(pDev);
            }
        }

        public void Resize(uint w, uint h, float scale)
        {
            if (_appHandle != IntPtr.Zero) _resize(_appHandle, w, h, scale);
        }

        public void RenderFrame()
        {
            if (_appHandle != IntPtr.Zero) _render(_appHandle);
        }

        public void OnKey(WerkKey key, bool pressed)
        {
            if (_appHandle != IntPtr.Zero) _onKey(_appHandle, key, pressed);
        }

        public void PlayerTick(int positionMs, int durationMs)
        {
            if (_appHandle != IntPtr.Zero) _playerTick(_appHandle, positionMs, durationMs);
        }

        public void PlayerError(string errorMsg)
        {
            if (_appHandle == IntPtr.Zero) return;
            IntPtr pErr = Marshal.StringToHGlobalAnsi(errorMsg ?? "AVPlayError");
            try { _playerError(_appHandle, pErr); }
            finally { Marshal.FreeHGlobal(pErr); }
        }

        public void OnLifecycle(WerkLifecycle ev)
        {
            if (_appHandle != IntPtr.Zero) _lifecycle(_appHandle, ev);
        }

        public void Dispose()
        {
            if (_appHandle != IntPtr.Zero)
            {
                _destroy(_appHandle);
                _appHandle = IntPtr.Zero;
            }
        }
    }
}
