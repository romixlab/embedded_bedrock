# bedrock_watchdog

The hardware watchdog of a bedrock firmware, and the rule for feeding it.

- Every work loop that must not stall owns a `Heartbeat` and beats it once per pass.
- One feeder in thread mode (a task, never an interrupt) checks the hearts every `Rule::feed_every`. It feeds the
  hardware only when every heart beat since the last check, so a hang anywhere resets the chip.
- `rp235x`: the RP2350 watchdog, started first thing in `main`, before the clocks.

A watchdog reset counts as an abnormal reset in `bedrock_crash`'s `RescuePolicy`: repeated hangs end in the ROM
bootloader.
