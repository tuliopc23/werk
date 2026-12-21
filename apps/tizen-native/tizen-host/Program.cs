using System;
using System.IO;
using System.Runtime.InteropServices;
using ElmSharp;
using Tizen.Applications;

namespace WerkTizen
{
    /// Minimal .NET host for Samsung Tizen 4.0-5.5 (Q60T):
    /// 1. Lowered ElmSharp.Window("video") { Alpha = true } behind the GL surface
    /// 2. Foreground ElmSharp GLView (GLES2) hosting Rust + Slint 1.19.1 FemtoVG
    /// 3. ARMv7 memfd_create (syscall 385) loader for Public-cert sideloading
    /// 4. Topmost media-key grab on the FOREGROUND window (prevents Samsung "Not Available" toast)
    /// 5. 1x1 degenerate surface guard + WavPlayer SFX gated on active video + AVPlay bridge with error failover
    internal sealed class App : CoreUIApplication
    {
        [DllImport("libEGL.so.1")]
        private static extern IntPtr eglGetProcAddress(string procname);

        private Window _videoWindow;
        private Window _glWindow;
        private GLView _glView;
        private NativeBridge _bridge;
        private TvPlayer _player;
        private SfxBridge _sfx;
        private System.Threading.Timer _tickTimer;

        // Keep delegates rooted so GC never collects native callback trampolines
        private GlGetProcAddressFn _glGetProc;
        private GlBoolFn _glMakeCurrent;
        private GlBoolFn _glSwapBuffers;
        private VoidHostFn _requestRedraw;
        private SfxPlayFn _sfxPlay;
        private VoidHostFn _appExit;
        private PlayerOpenFn _playerOpen;
        private PlayerSetPausedFn _playerSetPaused;
        private PlayerSeekFn _playerSeek;
        private PlayerSetAudioTrackFn _playerSetAudioTrack;
        private PlayerSetDisplayModeFn _playerSetDisplayMode;
        private PlayerSetSpeedFn _playerSetSpeed;
        private VoidHostFn _playerStop;

        private static string SysInfo(string key) =>
            Tizen.System.Information.TryGetValue(key, out string v) ? v : "";

        protected override void OnCreate()
        {
            base.OnCreate();
            Elementary.Initialize();
            Elementary.ThemeOverlay();
            HostLog.Start(DirectoryInfo.Data);
            HostLog.Write($"starting Werk Native on Tizen {SysInfo("http://tizen.org/feature/platform.version")} ({SysInfo("http://tizen.org/system/model_name")})");

            // 1. Hardware video plane window (lowered beneath the GL UI surface)
            _videoWindow = new Window("video") { Alpha = true };
            _videoWindow.Resize(1920, 1080);
            _videoWindow.Show();
            _videoWindow.Lower();
            _player = new TvPlayer(_videoWindow);
            _player.PlaybackError += err => EcoreMainloop.PostAndWakeUp(() => _bridge?.PlayerError(err));
            _sfx = new SfxBridge(() => _player.IsActive);

            // 2. Foreground GLES2 window hosting Rust + Slint FemtoVG
            _glWindow = new Window("werk-gl") { Alpha = true };
            _glWindow.Resize(1920, 1080);
            _glWindow.Show();

            // Grab media keys on the FOREGROUND window (not _videoWindow) to suppress Samsung "Not Available" toast
            foreach (string key in RemoteInput.MediaKeysToGrab)
            {
                try { _glWindow.WinKeyGrab(key, KeyGrabMode.Topmost); }
                catch (Exception ex) { HostLog.Write($"keygrab {key}: {ex.Message}"); }
            }

            _glWindow.KeyDown += (_, e) =>
            {
                HostLog.Write($"key: {e.KeyName}");
                int mapped = RemoteInput.MapKeyName(e.KeyName);
                if (mapped >= 0) _bridge?.OnKey((WerkKey)mapped, true);
            };

            string libPath = Path.Combine(
                Path.GetDirectoryName(DirectoryInfo.Resource.TrimEnd('/')),
                "lib",
                "libwerk_tizen.so");
            _bridge = new NativeBridge(libPath);
            HostLog.Write($"loaded libwerk_tizen.so via {_bridge.LoadedBy}");

            _glView = new GLView(_glWindow);
            _glView.SetMode(GLViewMode.Alpha | GLViewMode.Stencil | GLViewMode.Direct);
            _glView.SetResizePolicy(GLViewResizePolicy.Recreate);
            _glView.SetRenderPolicy(GLViewRenderPolicy.OnDemand);
            _glView.Resize(1920, 1080);

            _glGetProc = (_, namePtr) =>
            {
                string name = Marshal.PtrToStringAnsi(namePtr);
                return string.IsNullOrEmpty(name) ? IntPtr.Zero : eglGetProcAddress(name);
            };
            _glMakeCurrent = _ => true;
            _glSwapBuffers = _ => true;
            _requestRedraw = _ => EcoreMainloop.PostAndWakeUp(() => _glView?.Change());
            _sfxPlay = (_, sfxId) => EcoreMainloop.PostAndWakeUp(() => _sfx?.Play(sfxId));
            _appExit = _ => EcoreMainloop.PostAndWakeUp(Exit);
            _playerOpen = (_, urlPtr, uaPtr, cookiePtr, startMs, useBlankSrt) =>
            {
                string url = urlPtr != IntPtr.Zero ? Marshal.PtrToStringAnsi(urlPtr) : "";
                string ua = uaPtr != IntPtr.Zero ? Marshal.PtrToStringAnsi(uaPtr) : "";
                string cookie = cookiePtr != IntPtr.Zero ? Marshal.PtrToStringAnsi(cookiePtr) : "";
                EcoreMainloop.PostAndWakeUp(() => _ = _player?.LoadAsync(url, ua, cookie, startMs, useBlankSrt));
            };
            _playerSetPaused = (_, paused) => EcoreMainloop.PostAndWakeUp(() => _player?.SetPaused(paused));
            _playerSeek = (_, posMs) => EcoreMainloop.PostAndWakeUp(() => _ = _player?.SeekAsync(posMs));
            _playerSetAudioTrack = (_, trackIdx) => EcoreMainloop.PostAndWakeUp(() => _player?.SetAudioTrack(trackIdx));
            _playerSetDisplayMode = (_, mode) => EcoreMainloop.PostAndWakeUp(() => _player?.SetDisplayFitMode(mode));
            _playerSetSpeed = (_, rate) => EcoreMainloop.PostAndWakeUp(() => _player?.SetSpeed(rate));
            _playerStop = _ => EcoreMainloop.PostAndWakeUp(() => _player?.Close());

            _glView.InitializeCallback = () =>
            {
                var cbs = new WerkHostCallbacks
                {
                    UserData = IntPtr.Zero,
                    GlGetProcAddress = Marshal.GetFunctionPointerForDelegate(_glGetProc),
                    GlMakeCurrent = Marshal.GetFunctionPointerForDelegate(_glMakeCurrent),
                    GlSwapBuffers = Marshal.GetFunctionPointerForDelegate(_glSwapBuffers),
                    RequestRedraw = Marshal.GetFunctionPointerForDelegate(_requestRedraw),
                    SfxPlay = Marshal.GetFunctionPointerForDelegate(_sfxPlay),
                    AppExit = Marshal.GetFunctionPointerForDelegate(_appExit),
                    PlayerOpen = Marshal.GetFunctionPointerForDelegate(_playerOpen),
                    PlayerSetPaused = Marshal.GetFunctionPointerForDelegate(_playerSetPaused),
                    PlayerSeek = Marshal.GetFunctionPointerForDelegate(_playerSeek),
                    PlayerSetAudioTrack = Marshal.GetFunctionPointerForDelegate(_playerSetAudioTrack),
                    PlayerSetDisplayMode = Marshal.GetFunctionPointerForDelegate(_playerSetDisplayMode),
                    PlayerSetSpeed = Marshal.GetFunctionPointerForDelegate(_playerSetSpeed),
                    PlayerStop = Marshal.GetFunctionPointerForDelegate(_playerStop)
                };
                _bridge.Init(
                    DirectoryInfo.Data,
                    DirectoryInfo.Cache,
                    DirectoryInfo.Resource,
                    SysInfo("http://tizen.org/feature/platform.version"),
                    SysInfo("http://tizen.org/system/model_name"),
                    SysInfo("http://tizen.org/system/tizenid"),
                    1920,
                    1080,
                    1.0f,
                    ref cbs);
            };

            _glView.ResizeCallback = () =>
            {
                var geom = _glView.Geometry;
                // Guard against Samsung's degenerate 1x1 first-frame surface bug
                if (geom.Width >= 320 && geom.Height >= 240)
                    _bridge.Resize((uint)geom.Width, (uint)geom.Height, 1.0f);
            };

            _glView.RenderCallback = () => _bridge?.RenderFrame();
            _glView.Show();

            // Push AVPlay position/duration ticks every 500ms to drive OSD progress, custom Slint subtitles, and scrobbling
            _tickTimer = new System.Threading.Timer(_ =>
            {
                if (_player == null || !_player.IsActive) return;
                var (pos, dur) = _player.GetProgress();
                if (dur > 0) EcoreMainloop.PostAndWakeUp(() => _bridge?.PlayerTick(pos, dur));
            }, null, 500, 500);
        }

        protected override void OnPause()
        {
            _bridge?.OnLifecycle(WerkLifecycle.Pause);
            base.OnPause();
        }

        protected override void OnResume()
        {
            base.OnResume();
            _bridge?.OnLifecycle(WerkLifecycle.Resume);
        }

        protected override void OnLowMemory(LowMemoryEventArgs e)
        {
            _bridge?.OnLifecycle(WerkLifecycle.LowMemory);
            base.OnLowMemory(e);
        }

        protected override void OnTerminate()
        {
            _tickTimer?.Dispose();
            _bridge?.OnLifecycle(WerkLifecycle.Terminate);
            _player?.Dispose();
            _bridge?.Dispose();
            base.OnTerminate();
        }

        static void Main(string[] args) => new App().Run(args);
    }
}
