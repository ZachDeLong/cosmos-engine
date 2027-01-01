# Black blotches and thin lines on Rhea

1 January 2027. A fix with a test. What Zach asked for after candidate 3: mend Rhea's ground now, leave the cloud and the ring for 0.6.

**In short.** An hour after Dione hit it, Rhea was covered in black blotches and lines like those of a map of heights. Both came from how the ground is lit, not from the pieces. Each was made visible by drawing the parts of the light as colours.

| What one saw | Why | Now |
|---|---|---|
| Round black blotches, some with a tail | Pieces that had turned to fog still stood before the Sun as solid balls, and threw a second shadow beside that of the fog | They fade from the Sun's picture as they turn to fog |
| The same, smaller, where the Sun is low | A single piece that sticks out of rough ground throws a long shadow there | Broken ground counts as known to two pieces' width, and the lower the Sun the more something has to stand out |
| Speckles, and lines around the speckles | The painted grain was finer than a pixel, and finer than the steps of the half-precision numbers that say where the ground is from | Each octave of the grain fades before it gets that fine |
| Curled lines | Matter from far apart lies side by side after the hit. The grain goes by where matter is from, so it was squeezed into lines there | No grain where that place leaps from pixel to pixel |
| Black slits at the edge of the night | Small slopes turned quite away from a low Sun | Hollows in fresh ice get light from the slopes around them, 0.45 of the even ground's. That number was chosen by eye |

**Measured** on the same pieces, 1.3 hours after the touch, by `rhea_has_no_blotches_after_a_hit`:

| | candidate 3 | now | bound |
|---|---|---|---|
| Pixels that stand out from what is around them by more than 12 of 255 | 43% | 2% | 5% |
| Of the day side, darker than 30 of 255 | 14% | 0% | 2% |

The bounds were set after seeing both numbers, so they guard the fix and do not prove it. The test takes the morning of 1 January 2027, when the sheet showed the fault. On 22 December the cloud hides Rhea.

**Other hits.** At 45 degrees and head-on, 3 km/s, 0.03 to 1.5 hours, from 6 radii, the cloud looks the same. The head-on hit had the same lines, and they are gone. A picture takes 1.6 to 3.8 ms against 1.7 to 3.6 ms before, on the RTX at 2560 x 1440. The PC was not kept idle for that.

**Left.** Smooth white ice has less grain than before. The black patch to the right of Rhea is in both versions: it lies on the side away from the Sun, and I take it for Rhea's own shadow. The white mass at the right edge is left for 0.6.
