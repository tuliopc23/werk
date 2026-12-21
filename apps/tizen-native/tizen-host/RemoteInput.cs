using System;

namespace WerkTizen
{
    /// Maps Samsung TV remote key names (GLKey.KeyPressedName / EvasKeyEventArgs.KeyName)
    /// into the flat WerkKey enum expected by libwerk_tizen.so.
    internal static class RemoteInput
    {
        public static readonly string[] MediaKeysToGrab =
        {
            "XF86AudioPlayPause",
            "XF86AudioPlay",
            "XF86AudioPause",
            "XF86PlayBack",
            "XF86AudioStop",
            "XF86AudioRewind",
            "XF86AudioNext",
            "XF86AudioPrev"
        };

        public static int MapKeyName(string keyName)
        {
            if (string.IsNullOrEmpty(keyName)) return -1;
            return keyName switch
            {
                "Up" => 0,
                "Down" => 1,
                "Left" => 2,
                "Right" => 3,
                "Return" or "KP_Enter" or "Select" => 4,
                "XF86Back" or "Escape" or "Cancel" => 5,
                "XF86AudioPlay" => 6,
                "XF86AudioPause" => 7,
                "XF86AudioPlayPause" or "XF86PlayBack" => 8,
                "XF86AudioStop" => 9,
                "XF86AudioNext" or "XF86Forward" => 10,
                "XF86AudioPrev" or "XF86AudioRewind" => 11,
                "XF86RaiseChannel" => 12,
                "XF86LowerChannel" => 13,
                "XF86PreviousChannel" => 14,
                "XF86Info" => 15,
                "XF86Guide" => 16,
                "XF86Red" => 17,
                "XF86Green" => 18,
                "XF86Yellow" => 19,
                "XF86Blue" => 20,
                "XF86Exit" => 21,
                _ => -1
            };
        }
    }
}
