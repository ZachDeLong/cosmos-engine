# Why did the viewer die on built-in graphics?

23 December 2026 · Claude · `claude/amd-start`, on 38269e4 · exploratory (Tier 2)

**Question.** In a window on the graphics built into a Ryzen 7 9700X, the viewer often ended in its first seconds with "The device is poisoned". Off screen it never did. Why, is it new in 0.3.0, and what would a player see?

**Earlier work.** [Solid moons on slow cards](solid-moons-slow-cards.md) saw it in 3 of 12 starts and left it open.

## Answer

**Nothing was wrong with the card. wgpu gave up on it.** On Windows, wgpu waits up to a second for each picture that the driver hands it. A picture that took longer counted as an unknown error, and wgpu declares the card lost after one of those. The first error is `VK_TIMEOUT`, from the wait for the fence in `NativeSwapchain::acquire` (wgpu-hal 30.0.2). Windows logged no driver reset for any of the starts below.

**It happens whenever the card has more than a second of work queued.** Two ways lead there:

- **The viewer's own work.** An untouched ring of 1 million took up to 1,024 steps in one frame. That is 1.26 s on this card, so the top speed ended the program within seconds, every time.
- **Another program's work.** That explains why it came and went.

**It is not new.** The 0.2.0 download does the same.

| Before the change, 0.2.0 and 0.3.0 | Starts | Died |
|---|---:|---:|
| Usual speed, card free or partly used by others | 23 | 0 |
| 100,000 particles, top speed | 2 | 0 |
| 1 million, top speed | 7 | 7 |
| Usual speed, beside two programs with calls of up to 0.8 s | 7 | 6 |

The first row has the opening, the ring with and without solid moons, the patch, and 100,000 and 1 million particles. After the change none of 15 starts died: 5 at top speed, 5 beside the two programs, and 5 others. [All starts](built-in-graphics-start-results.txt).

## What changed

1. **wgpu's own mend,** [gfx-rs/wgpu#11000](https://github.com/gfx-rs/wgpu/pull/11000), in a copy of wgpu-hal 30.0.2 ([third_party](../../third_party/README.md)). No release has it yet. It alone keeps the program alive, at 0.65 frames a second with 1 million at top speed.
2. **A late picture is skipped,** and the card gets nothing new until it has caught up, or for a second.
3. **An untouched ring takes fewer steps a frame on a slow card,** no more than fit in a tenth of a second by the card's clock. Moved and solid moons had that limit. The same ring then draws 4 to 6 frames a second, and time runs slower. If the speed is set before the first frame, that frame still takes all 1,024.
4. **A card that is really lost gets a plain message** that says what to try, instead of a panic.

## Does the RTX notice?

No. Two recorded runs (100,000 with changes of mass, 1 million with solid moons and a throw) replay to the same digest in both builds. 100 million at a fixed 6 steps a frame ends with the same digest live. 1,024 steps of 1 million take 41 to 45 ms there, 6 of 100 million 31 ms, so the new limit never applies. No kernel changed.

## The test

`late_picture` opens a window and gives the card 1.6 s of work after each picture, in pieces of 60 ms. With the old wgpu-hal it lost the card at the third picture. With the mend, 6 of 12 pictures came and 6 were late.

```sh
VK_LOADER_DRIVERS_SELECT='*amd*' cargo test --release -p cosmos-viewer --test late_picture -- --ignored --nocapture
```

## What it does not show

- **One computer.** Its monitors hang on the RTX, so every picture crosses from one card to the other. A laptop with only built-in graphics may be better or worse. Intel's were not tried.
- **The screen asleep or locked.** It was on throughout.
- **A slower card.** Steps that a replay takes in one batch, and those of a ring above 1 million before the first timing, are not limited by the clock. At a third of this card's speed they could last the two seconds after which Windows resets the driver. That is a real loss, and ends with the message.
- **Real resets.** Windows logged three for this card in the night before (0:23, 1:03 and 4:46), when other trials ran on it. I did not look into which.
- **NVIDIA.** [Others report](https://github.com/gfx-rs/wgpu/issues/11183) the same loss there after a stall of the whole computer. The mend covers it, but I did not provoke it on the RTX.
