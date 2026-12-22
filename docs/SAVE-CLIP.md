# A "Save clip" button without ffmpeg

A note, not a plan. Nothing here is built or tried.

`--record` pipes pictures to `ffmpeg`, which a player does not have. Windows can write the same MP4 by itself: Media Foundation has an H.264 encoder and an MP4 writer behind one interface, the [Sink Writer](https://learn.microsoft.com/en-us/windows/win32/medfound/tutorial--using-the-sink-writer-to-encode-video). It takes plain pictures, converts their colours and, if asked, uses the graphics card's encoder.

**How it could work.** The button is **Save the last 15 seconds**, pressed after something good has happened. The run is recorded anyway, so the program only has to remember the camera and the clock of the last 15 seconds, a few kilobytes. It then goes back in the run as the timeline does, draws those seconds again at an even 60 pictures a second, hands them to Windows, and returns to where the player was. Nothing is captured while playing, so playing costs nothing, and the clip is smooth even if the screen was not. It says how far it is, and Esc cancels. The file goes beside the saved runs.

**What it would add.**

- *Dependencies:* none that are not in the build already. `windows` 0.62 comes with wgpu; it needs its Media Foundation parts switched on. No DLL to ship and no licence to add. The program should grow by well under a megabyte.
- *Code:* about 300 lines: the writer behind what `record.rs` does now, the remembered camera, the button. Two to three days with testing. The COM calls are `unsafe`, so they belong in one small file.
- *Waiting:* the way back plus the drawing. At 1 million particles probably a few seconds. At 50 million going back alone takes as long as the timeline does.

**What could go wrong.**

- The N editions of Windows come [without Media Foundation](https://support.microsoft.com/en-us/windows/experience/platform-variants/media-feature-pack-for-windows-n). It has to be loaded when the button is pressed, not when the program starts, or the program would not start there.
- Encoders differ between graphics cards. Fall back to the one in Windows, which uses the processor.
- Dark skies with faint stars compress badly, so give it a high bit rate, about 20 Mbit/s: 40 MB for 15 seconds.

**Instead of that.** The `png` crate already in the build can write animated PNGs, but they would be huge. GIF has 256 colours, too few for the ring's shading. An encoder in Rust (AV1) or a bundled ffmpeg adds a large dependency and its licence.

**First step if wanted:** half a day to write 15 seconds of the present picture to an MP4 on the RTX 5060 Ti and on the AMD graphics in the processor, and look at them.
