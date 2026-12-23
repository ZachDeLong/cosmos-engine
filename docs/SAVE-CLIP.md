# Saving a clip

**Save clip** on the timeline, or **V**, writes the last 15 seconds of a run to the player's Videos folder as an MP4: H.264, 1920 x 1080, 60 pictures a second, about 10 Mbit/s. After going back on the timeline it takes the 15 seconds from there on, at the present speed, with slow motion where playing on would have it. No ffmpeg is needed. The code is in `clip.rs` (what to draw, and the button) and `mp4.rs` (the video).

## How it works

1. **Nothing is captured while playing.** After every frame the viewer notes which of the run's events had happened, the time past the last step, and the camera: about 100 bytes, kept for 15 seconds of play. Pauses are left out.
2. **The run goes back** in its own record, as the timeline does (ADR-041), to before the first picture.
3. **Every sixtieth of a second is drawn again** into a picture of the clip's own size, with the same code that draws the window. Particles and moons are where they were on screen, and a throw comes at the same moment. If the screen was slow or uneven, the clip is not. The line that says "Exploratory", and with solid moons that the splash is a simple rule, is in the picture; panels, orbit numbers and hints are not.
4. **The run returns** to where it was, and goes on or stays paused as before.
5. **Windows' own encoder** makes the video on another thread, in memory. The file is written when it is whole, under a name that is still free.

The window can be resized, covered or minimised meanwhile. Esc or closing the program stops the clip, and leaves no file. Only when all pictures are drawn and the file is being finished is it too late for that: then Esc does nothing, and closing waits a moment until the file is written. If the computer goes off in that moment, half a file can stay. If the disk is full, the folder cannot be written to or there is no encoder, a line on screen says so and the run is as it was.

## What it takes

On an RTX 5060 Ti and a Ryzen 7 9700X, 22 December 2026, at 1080p, three trials each unless noted.

| | 1 million | 50 million |
|---|---:|---:|
| Frame time while playing, before | 1.22 to 1.43 ms | 5.47 to 7.09 ms |
| Frame time while playing, with this | 1.32 to 1.39 ms | 5.47 to 5.84 ms |
| Saving 15 seconds of a young run | 2.4 to 2.8 s | 7.3 s |
| Size of the file | 18.2 to 18.8 MB | 18.4 to 18.5 MB |

Frame times are medians, at 1 million those of the viewer benchmark (`--bench`, interactive), which does not wait for the screen. The difference is within the noise of a computer that was also doing other work: playing costs one small note a frame. The game waits while a clip is saved. The sizes are those of 22 December. Since then the encoder works in another way (see below), and three clips, calm and busy, had 18.5 to 18.9 MB. On the AMD graphics built into the processor, one clip of 6.4 seconds took 10 s at 1 million.

The run keeps its bits. In every trial, live runs with a clip in the middle ended with the digest that their record gives when it is replayed: at 1 and 50 million particles, after a throw and with two moons that meet, on the AMD graphics too, and also when the clip was stopped with Esc, the window was minimised or resized, or the encoder failed. `tests/clip.rs` checks this with the real program.

## Choices

- **From the record, not from the screen.** Capturing all the time would cost every player a copy of every frame, and the clip would show each hitch. The price is a wait. A run that is not recorded cannot be saved as a clip.
- **Always 1080p.** The clip is drawn for it, so a small window does not make a small clip, and one of 4K does not make one that nobody can send. Points of light keep the size and brightness they have in the window. A window of another shape shows a little more or less at the sides.
- **The encoder in Windows, not the graphics card's.** It took about half a millisecond a picture here, it behaves the same everywhere, and it leaves the graphics card to the ring.
- **9.7 Mbit/s, the same in every second.** Discord takes files up to 20 MB from everyone. With a free hand, as it had at first, the encoder spent sixteen times its share on the first second of a ring that a moon had stirred up: that clip had 43 MB, and its later seconds looked poor. Now it settles each picture on its own. The same clip has 18.8 MB, and a calm one loses a little sharpness that I could only measure (41 instead of 43 dB). A picture of pure noise would still be larger. Single particles are the hardest thing to compress, so the finest grain of a scattered ring is softer in the clip than on screen.
- **No new dependency.** The `windows` crate, 0.62, comes with wgpu; the viewer now uses it directly for Media Foundation. Its libraries are loaded when a clip is started, because the N editions of Windows do not have them and the program would not start there.

## Limits

- Above about one and a half moon periods a second several steps fall into one picture. The clip shows the moments in between on a second copy of the ring that goes ahead ([slow motion](../research/notes/slow-motion.md)). A large ring needs free graphics memory for that, about 1.2 GB at 50 million. Without it, particles only go round at their distance, and with solid moons a picture shows at most one step past what it is drawn from, so the clip moves less evenly.
- The ring patch has no record, so it has no clips.
- Going back takes longer the older the run is: see ADR-041.
- No sound; there is none.
- Media Foundation can put the index at the front of the file, which browsers like, but into memory it then writes a broken file. `mp4.rs` moves the index itself.
- A full disk was tried only in a test that makes the writing fail, not on a real one.
