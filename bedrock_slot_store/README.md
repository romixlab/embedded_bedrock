# bedrock_slot_store

A `no_std` store for one document in NOR flash that is too large for settings: a keymap, a calibration table, an
image. The document is kept in two slots, so a power cut at any flash word leaves the old or the new one whole. It is
uploaded in chunks, without a copy in RAM.

The [slot store page](../book/slot_store.md) describes the on-flash format, the recovery, and the use on the RP2350,
the STM32G0, and the STM32H7. The crate's documentation has an example.
