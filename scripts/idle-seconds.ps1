# Whole seconds since somebody last touched the keyboard or the mouse.
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class Idle {
    [StructLayout(LayoutKind.Sequential)] struct Last { public uint size, time; }
    [DllImport("user32.dll")] static extern bool GetLastInputInfo(ref Last l);
    public static int Seconds() {
        var l = new Last(); l.size = 8;
        GetLastInputInfo(ref l);
        return (Environment.TickCount - (int)l.time) / 1000;
    }
}
'@
[Idle]::Seconds()
