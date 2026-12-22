# Can a tracer's motion fit in 8 bytes?

Tier 2, exploratory · 22 December 2026 · Claude

**Question.** A large ring reads and writes 16 bytes of motion per tracer in every pass. In 8 bytes it would be at most about 1.5 times faster ([count](../../docs/OPTIMIZATION.md)). Is there a format that keeps the accuracy?

**Rule, set before the run.** With the moon left alone for ten periods, 99% of tracers must end within 10⁻⁴ of their radius of the same run without rounding. That is a tenth of what the sandbox claims in total. If no 8-byte format does that on the CPU in f64, no kernel gets written.

**Expected.** Plain 16-bit numbers fail by a factor of 100 or more, because an error in the orbit's size grows into a much larger error along the orbit. Storing the orbit instead of the motion, with a range that fits each tracer, comes near the limit. 12 bytes pass easily.
