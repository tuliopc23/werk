// Links libwerk_tizen.so itself, for TVs that refuse to load a sideloaded
// library: the file is copied into anonymous memory, which they allow, and
// relocated here. After iqui27/nuvio-native-legacy's loader for Tizen 4 and 5
// (GPL-3.0), with thread-local storage added.
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;

namespace WerkTizen
{
    internal static unsafe class ElfLoader
    {
        [DllImport("libc.so.6", SetLastError = true)]
        private static extern IntPtr mmap(IntPtr addr, IntPtr length, int prot, int flags, int fd, IntPtr offset);
        [DllImport("libc.so.6", SetLastError = true)]
        private static extern int mprotect(IntPtr addr, IntPtr length, int prot);
        [DllImport("libc.so.6", SetLastError = true)]
        private static extern int syscall(int number, IntPtr start, IntPtr end, int flags);
        [DllImport("libdl.so.2")]
        private static extern IntPtr dlopen(string name, int flags);
        [DllImport("libdl.so.2")]
        private static extern IntPtr dlsym(IntPtr handle, string name);

        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        private delegate void InitFn(int argc, IntPtr argv, IntPtr envp);
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
        private delegate int TlsInitFn(IntPtr image, IntPtr filled, IntPtr size, IntPtr align);

        private const int ProtRead = 1, ProtWrite = 2, ProtExec = 4;
        private const int MapPrivate = 2, MapAnonymous = 0x20;
        private const int RtldNow = 2, RtldGlobal = 0x100;
        private const int ArmCacheflush = 0x0f0002;
        private const uint Page = 4096;
        private const uint PtLoad = 1, PtDynamic = 2, PtTls = 7;
        private const uint Abs32 = 2, TlsModule = 17, TlsOffset = 18, GlobDat = 21, JumpSlot = 22, Relative = 23;

        /// Maps and links the library, and returns how to find what it exports.
        public static Func<string, IntPtr> Load(byte[] elf)
        {
            fixed (byte* file = elf)
            {
                if (elf.Length < 52 || U32(file) != 0x464c457f || file[4] != 1 || U16(file + 18) != 40)
                    throw new InvalidOperationException("not a 32-bit ARM library");
                byte* headers = file + U32(file + 28);
                int size = U16(file + 42), count = U16(file + 44);

                uint low = uint.MaxValue, high = 0;
                byte* dynamic = null, tls = null;
                for (int i = 0; i < count; i++)
                {
                    byte* h = headers + i * size;
                    uint type = U32(h), at = U32(h + 8), length = U32(h + 20);
                    if (type == PtLoad) { low = Math.Min(low, at & ~(Page - 1)); high = Math.Max(high, at + length); }
                    else if (type == PtDynamic) dynamic = h;
                    else if (type == PtTls) tls = h;
                }
                if (dynamic == null || high == 0) throw new InvalidOperationException("the library has no dynamic table");

                uint span = ((high - low) + Page - 1) & ~(Page - 1);
                IntPtr map = mmap(IntPtr.Zero, (IntPtr)(int)span, ProtRead | ProtWrite, MapPrivate | MapAnonymous, -1, IntPtr.Zero);
                if (map == (IntPtr)(-1)) throw new InvalidOperationException("no memory for the library: errno " + Marshal.GetLastWin32Error());
                byte* memory = (byte*)map;
                byte* bias = memory - low;
                for (int i = 0; i < count; i++)
                {
                    byte* h = headers + i * size;
                    if (U32(h) != PtLoad) continue;
                    Marshal.Copy(elf, (int)U32(h + 4), (IntPtr)(bias + U32(h + 8)), (int)U32(h + 16));
                }

                var table = new Table();
                var needed = new List<uint>();
                for (byte* d = bias + U32(dynamic + 8); U32(d) != 0; d += 8)
                {
                    uint value = U32(d + 4);
                    switch (U32(d))
                    {
                        case 1: needed.Add(value); break;
                        case 2: table.PltSize = value; break;
                        case 4: table.Hash = bias + value; break;
                        case 5: table.Strings = bias + value; break;
                        case 6: table.Symbols = bias + value; break;
                        case 17: table.Rel = bias + value; break;
                        case 18: table.RelSize = value; break;
                        case 23: table.Plt = bias + value; break;
                        case 25: table.Init = bias + value; break;
                        case 27: table.InitSize = value; break;
                    }
                }
                if (table.Symbols == null || table.Strings == null || table.Hash == null)
                    throw new InvalidOperationException("the library has no symbol table");
                foreach (uint name in needed)
                {
                    string lib = Text(table.Strings + name);
                    if (dlopen(lib, RtldNow | RtldGlobal) == IntPtr.Zero)
                        HostLog.Write("elf: dlopen failed for " + lib);
                }

                IntPtr tlsAddress = (IntPtr)Find(table, bias, "werk_tls_get_addr");
                Relocate(table, bias, table.Rel, table.RelSize, tlsAddress);
                Relocate(table, bias, table.Plt, table.PltSize, tlsAddress);

                // Union permissions per 4 KiB page so adjacent RX/RW PT_LOAD segments
                // sharing a boundary page never strip PROT_EXEC from executable code,
                // then coalesce contiguous runs to avoid creating thousands of VMAs
                // and use pointer arithmetic (`byte*`) so ARM addresses >= 0x80000000
                // never trigger IntPtr(long) OverflowException on 32-bit .NET.
                int pageCount = (int)(span / Page);
                var pageProt = new byte[pageCount];
                for (int i = 0; i < count; i++)
                {
                    byte* h = headers + i * size;
                    if (U32(h) != PtLoad) continue;
                    uint flags = U32(h + 24);
                    byte prot = (byte)(((flags & 4) != 0 ? ProtRead : 0) | ((flags & 2) != 0 ? ProtWrite : 0) | ((flags & 1) != 0 ? ProtExec : 0));
                    uint startOff = (U32(h + 8) - low) & ~(Page - 1);
                    uint endOff = ((U32(h + 8) - low) + U32(h + 20) + Page - 1) & ~(Page - 1);
                    int first = (int)(startOff / Page);
                    int last = Math.Min(pageCount, (int)(endOff / Page));
                    for (int p = first; p < last; p++)
                        pageProt[p] |= prot;
                }
                int runStart = 0;
                while (runStart < pageCount)
                {
                    byte prot = pageProt[runStart];
                    int runEnd = runStart + 1;
                    while (runEnd < pageCount && pageProt[runEnd] == prot)
                        runEnd++;
                    if (prot != 0)
                    {
                        byte* addr = memory + (uint)runStart * Page;
                        uint len = (uint)(runEnd - runStart) * Page;
                        if (mprotect((IntPtr)addr, (IntPtr)(int)len, prot) != 0 && (prot & ProtExec) != 0)
                            throw new InvalidOperationException("this TV refuses executable memory: errno " + Marshal.GetLastWin32Error());
                    }
                    runStart = runEnd;
                }
                syscall(ArmCacheflush, map, (IntPtr)(memory + span), 0);

                if (tls != null)
                {
                    var init = Delegate<TlsInitFn>(Find(table, bias, "werk_tls_init"), "werk_tls_init");
                    if (init((IntPtr)(bias + U32(tls + 8)), (IntPtr)(int)U32(tls + 16), (IntPtr)(int)U32(tls + 20), (IntPtr)(int)U32(tls + 28)) != 0)
                        throw new InvalidOperationException("the library's thread storage could not be set up");
                }
                for (uint i = 0; i < table.InitSize / 4; i++)
                {
                    byte* start = (byte*)U32(table.Init + i * 4);
                    if (start == null || (uint)start == uint.MaxValue) continue;
                    Delegate<InitFn>(start, "an initialiser")(0, IntPtr.Zero, IntPtr.Zero);
                }

                Table kept = table;
                IntPtr based = (IntPtr)bias;
                return name => (IntPtr)Find(kept, (byte*)based, name);
            }
        }

        private struct Table
        {
            public byte* Symbols, Strings, Hash, Rel, Plt, Init;
            public uint RelSize, PltSize, InitSize;
        }

        private static void Relocate(Table table, byte* bias, byte* relocations, uint length, IntPtr tlsAddress)
        {
            var found = new Dictionary<uint, uint>();
            for (uint o = 0; o + 8 <= length; o += 8)
            {
                byte* r = relocations + o;
                uint* where = (uint*)(bias + U32(r));
                uint info = U32(r + 4), type = info & 0xff, symbol = info >> 8;
                switch (type)
                {
                    case 0: break;
                    case Relative: *where += (uint)bias; break;
                    case Abs32: *where += Resolve(table, bias, symbol, tlsAddress, found); break;
                    case GlobDat:
                    case JumpSlot: *where = Resolve(table, bias, symbol, tlsAddress, found); break;
                    // One module of our own: its number is never looked at.
                    case TlsModule: *where = 1; break;
                    case TlsOffset: *where += U32(table.Symbols + symbol * 16 + 4); break;
                    default: throw new InvalidOperationException("relocation type " + type + " is not one this loader knows");
                }
            }
        }

        private static uint Resolve(Table table, byte* bias, uint index, IntPtr tlsAddress, Dictionary<uint, uint> found)
        {
            if (found.TryGetValue(index, out uint known)) return known;
            byte* symbol = table.Symbols + index * 16;
            uint address;
            if (U16(symbol + 14) != 0) address = (uint)(bias + U32(symbol + 4));
            else
            {
                string name = Text(table.Strings + U32(symbol));
                // The system's knows nothing of a library it did not load.
                address = name == "__tls_get_addr" ? (uint)tlsAddress : (uint)dlsym(IntPtr.Zero, name);
                bool weak = symbol[12] >> 4 == 2;
                if (address == 0 && !weak && name.Length > 0)
                    throw new InvalidOperationException("this TV has no " + name);
            }
            found[index] = address;
            return address;
        }

        private static byte* Find(Table table, byte* bias, string name)
        {
            uint count = U32(table.Hash + 4);
            for (uint i = 1; i < count; i++)
            {
                byte* symbol = table.Symbols + i * 16;
                if (U16(symbol + 14) == 0 || U32(symbol + 4) == 0) continue;
                if (Text(table.Strings + U32(symbol)) == name) return bias + U32(symbol + 4);
            }
            return null;
        }

        private static T Delegate<T>(byte* code, string name) where T : System.Delegate
        {
            if (code == null) throw new InvalidOperationException("the library has no " + name);
            return Marshal.GetDelegateForFunctionPointer<T>((IntPtr)code);
        }

        private static string Text(byte* at) => Marshal.PtrToStringAnsi((IntPtr)at) ?? "";
        private static uint U32(byte* at) => *(uint*)at;
        private static ushort U16(byte* at) => *(ushort*)at;
    }
}
