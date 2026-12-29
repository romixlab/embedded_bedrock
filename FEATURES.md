# embedded_bedrock features and roadmap

This file is the single source of truth for what embedded_bedrock does, what is broken and what is planned, for
humans and AI agents alike. The changelogs ([template](firmware_template_skill/CHANGELOG.md), [crates](CHANGELOG.md))
record what changed and when; this file records the current state. It replaces the README checklists and holds the
device contract from our internal project notes.

Last full review: 3 Oct 2026 (commit `0f45039`; template 0.5.0, crates 0.1.0). Template statuses come from its
changelog, SKILL.md and the tested matrix in `references/frameworks.md`; crate statuses from the code.

## How to use this file

- **Status** of each item:
  - ✅ done (template: generated projects build for the tested matrix)
  - 🚧 in progress or partially done (the note says what is missing)
  - 🧪 implemented and builds, not tested on hardware yet
  - 🐛 implemented, but with known bugs
  - ⬜ stub: crate or API exists but does nothing yet
  - 📋 planned
  - 💡 idea, not committed to
  - ⛔ blocked (the note says on what)
  - 🔍 probably done or obsolete, needs a check before closing
- **IDs** (`TPL-4`, `DEV-2`) are stable: never renumber or reuse one. New items take the next free number of their
  area. Use the ID in commit messages, CHANGELOG entries and code `TODO`s (`// TODO(BLD-3): ...`).
- Items are grouped by area. Each area lists what works first, then open items by priority.
- When finishing work, update the item in the same commit: mark it ✅, add a pointer (generator option, template,
  crate) and move it up to the done items of its area. Don't delete done items. Items that turn out obsolete go to
  [Dropped and superseded](#dropped-and-superseded) with a one-line reason.
- A bug you find but don't fix gets an entry (🐛 on the feature, or a new item) with what triggers it.
- Small code-level gaps stay as `TODO` comments; only those that limit users or block a feature get an item.

## Firmware template (`TPL`)

The generator in `firmware_template_skill/` (template 0.5.0).

- ✅ **TPL-1 Chips**: STM32 (all parts in stm32-data-generated), RP2040 / RP2350 / RP2350B / RP2354, nRF52832 /
  52833 / 52840, nRF9160 / 9151, ESP32 family. `list-chips`, `chip-info`.
- ✅ **TPL-2 Frameworks**: embassy (default), stm32-hal2, stm32-rs per-series HALs (F0 / F1 / F3 / F4 / F7 / G0 /
  G4 / H7 / L0 / L4), bare cortex-m-rt.
- ✅ **TPL-3 Memory layout from chip data**: `memory.x` with all RAM banks, extra SRAM banks enabled and zeroed
  (`init_ram.rs`), dual-bank flash with the DFU region in bank 2, OTP region ignored. `memory-x`,
  `hubris-memory` (Hubris `memory.toml`).
- ✅ **TPL-4 Bootloader**: embassy-boot A/B layout and a `bootloader/` crate (STM32, RP, nRF). Hardware test of an
  update cycle: see TPL-21.
- ✅ **TPL-5 Settings store** (was: config page, one `CONFIG` sector): `--settings` reserves a `SETTINGS` region of
  `--settings-pages` erase pages at the end of flash, at the end of bank 2 on dual-bank parts (default 8 KiB, at least
  2: 4 × 2 KiB on STM32G0B1), and generates `src/settings.rs`: a `ww_settings` store (WireWeaver STD-32) on
  embassy-stm32's `Flash`, read through `ww_ecc_flash::EccSafeFlash` on G0 / H7 (SRV-19, NMI handler on G0) or
  `BlockingAsync` on parts without flash ECC, with one setting (`label`), writes once a change settles and an erase
  ahead after each write. The firmware crate declares wire version `w1.0`, as `#[derive(Settings)]` compiles only
  groups on a stable line (WireWeaver EVO-99). `--wire-weaver` serves it as `label: ww_user_info::UserInfo`, written before the call
  answers. Builds for the tested matrix. On Portwright B153A (16 Oct 2026, `--ww-transport rtt` through a J-Link,
  needs WireWeaver TR-13): label set over RTT, reloaded after a reset and after a power cut (USB unplugged). H7 and F4 built, not run. Code only for embassy on STM32 without `--bootloader` (TPL-24, TPL-25, TPL-26); elsewhere the
  region is reserved.
- ✅ **TPL-6 Logging**: defmt (explicit buffer size and level, optional non-blocking), RTT, esp-println, none.
- ✅ **TPL-7 Counters**: `cnt` RAM counters with `cnt!` in the main loop and `DefaultHandler`; backup-register
  counters that survive resets on STM32 (TAMP or RTC, not F1).
- ✅ **TPL-8 Size options**: pinned nightly, `build-std` core, `panic_immediate_abort`; flip-link on by default.
- ✅ **TPL-9 STM32 specifics**: SMPS supply config required (and checked) on H7 parts with SMPS pins; RTC quirk
  (backup domain not reset when `--rtc`); README with links to every datasheet and reference manual.
- 🧪 **TPL-10 WireWeaver device API** (0.5.0): `#![no_std]` API crate plus `src/ww.rs` server over USB (embassy-usb,
  STM32 / RP / nRF, HSI48 + CRS on STM32 where available) or RTT. Builds for the matrix; USB enumeration tested by
  hand only on the firmwares that adopted it.
- ✅ **TPL-11 Upgrades**: `bedrock_fw.json` records template commit, version and all answers; `new --answers`
  regenerates; `check-answers` lists new options; `compare` classifies files (take-new / merge / added / removed),
  3-way with a base. Generated `AGENTS.md` describes the report-first upgrade procedure.
- ✅ **TPL-12 rustfmt-clean output**: generated `.rs` files pass `rustfmt --edition 2024 --check` (0.4.3).
- ✅ **TPL-14 Template `ww.rs` on the current WireWeaver**: handlers take a request `Context`, `process_bytes` an
  `EventWriter` and the `Medium` (fixed after 0.5.0; usb_io_fw and portwright had adapted by hand).
- 🐛 **TPL-13 USB clock TODO on parts without HSI48 / CRS**: F411, L476, F103 generate a WireWeaver USB project with a
  clock TODO instead of a working 48 MHz setup (tested matrix notes).
- 🐛 **TPL-22 Small output regressions** (seen in the 15 Oct 2026 matrix run): `rustfmt --check` fails for
  stm32xx-hal F3 / L4 (`let mut led = gpiob.pb14.into_push_pull_output(..)` too long) and G4 (`init_ram.rs` `count`
  line); embassy STM32 parts without SMPS or USB clock lines (G0, L4) warn `let mut config` doesn't need `mut`.
- 📋 **TPL-15 Relocate the vector table to SRAM**.
- 📋 **TPL-16 RTIC** as a framework option.
- 📋 **TPL-17 TODO notes in generated code**: on git dependencies (update periodically) and when the defmt buffer is
  small.
- 🧪 **TPL-18 Board hardware from the preset**: generate peripheral and pin assignments from a board description
  instead of only the LED pin. Done: `[[leds]]` with several mono LEDs and RGB, active level and role, each pin on a
  timer channel through `bedrock_led` (`leds_pwm()`, `templates/app/src/led_multi.rs.j2`; embassy STM32; matrix
  `g0leds`, `h7rgb`); `[[buttons]]` as `buttons` in the API (`src/ww/buttons.rs`), `[[init]]` pins, `[bring_up]` code
  with its dependencies, `[usb]` product, manufacturer, vid and pid (`preset_hw()`, `usb_init_with_ids` of wire_weaver
  TR-17; matrix `h7ulpi`). Next: typed host methods for `buttons`.
- 📋 **TPL-19 Ozone and GDB / LLDB start scripts** in generated projects.
- 🔍 **TPL-20 Old cargo-generate template** (`bedrock_template/`): superseded by the skill; check nothing still uses
  it, then move it to *Dropped*. Its manifests are `Cargo.toml.liquid`: cargo scans every `Cargo.toml` of a git
  dependency's repo, and the template tags in them gave parse errors in firmware taking `bedrock_crash` from git.
- 📋 **TPL-21 Hardware test matrix**: bootloader update cycle, settings stored across a power cut, BKP counters across reset, WireWeaver USB
  enumeration, on at least one STM32, RP and nRF board.
- 📋 **TPL-24 Settings store with `--bootloader`**: the embassy-boot updater in `main` and `src/settings.rs` both
  take the `FLASH` peripheral; share one `Flash` (blocking mutex, as the updater already uses) and generate the
  settings code for bootloader layouts too. Until then `--settings --bootloader` reserves the region only.
- 🚧 **TPL-25 Settings store on RP and nRF** (and the HAL frameworks): RP 🧪: `src/settings.rs` for embassy on
  RP2040 / RP2350 without `--bootloader` (`settings_flash()` "rp", `app/src/settings.rs.j2`): `ww_settings` on
  embassy-rp's blocking `Flash` through `BlockingAsync`, the region of `--settings-pages` sectors at the end of flash
  as usb_io_fw's b200_board does. An erase or write stalls XIP: embassy-rp runs it from RAM with interrupts off, on
  core 0 only, pauses core 1 when it was started with `spawn_core1`, and waits for DMA reading flash. Built in the
  matrix (`rp2040h`, `rp2350h`), not run on a board yet. nRF (embassy-nrf's NVMC) and the HAL frameworks: region only
  so far.
- 📋 **TPL-26 Settings store on other ECC flash** (G4, L4, L5, U5, WB, WL, H5, C0, U0): needs an `EccSafeFlash`
  family in WireWeaver's `ww_ecc_flash` first (`FLASH_ECCR` address and NMI flow per family); region only so far.
- 🐛 **TPL-23 `init_ram.rs` not rustfmt clean for long bank names**: `xf3` (F303VC), `xg4` (G474RE) and `xl4`
  (L476RG) of the tested matrix fail `rustfmt --edition 2024 --check`: the `let count = ...` line for banks like
  `CCMRAM_ICODE` is over 100 columns and rustfmt breaks it after `=`. Found 15 Oct 2026.
- 🐛 **TPL-78 Fault handlers log and count (FLT-2)**: the generated `DefaultHandler` runs `cnt!`, `bkp_cnt!` and
  `error!`, and `HardFault` runs `bkp_cnt!` and `error!` with `Debug2Format` (`app/src/main.rs.j2`); the bootloader's
  `DefaultHandler` panics with a formatted message. That is what panicked in portwright FW-48. `bedrock-lint`
  FLT-2 flags it on nucleo_g0b1re_template, pico2_template, portwright, b135_fw and usb_io_fw. To do: record the
  IRQ number raw (a backup register or a static the next boot reads), keep HardFault to capture and reset. Found
  3 Nov 2026.
- ✅ **TPL-27 `just flash-bootsel` for RP targets**: a generated `justfile` (`app/justfile.j2`, `t.family == "rp"`
  only, both the plain and `--wire-weaver` layouts) with one recipe, `flash-bootsel [SERIAL]`: build release, then
  `ww dfu rp flash` (wire_weaver CLT-21) writes the ELF straight through PICOBOOT in the RP2040/RP2350 boot ROM
  (BOOTSEL mode), no probe, picotool, elf2uf2 or objcopy step; `SERIAL` waits for the device to (re)appear and
  come back. `references/frameworks.md`'s RP2040/RP235x alternative-runner line and both app/ww `README.md.j2`
  mention it. probe-rs stays the default `cargo run`/`cargo build` runner in `.cargo/config.toml`, untouched.
  Verified by generating an rp2040, an rp2350b `--wire-weaver` and an STM32 project; the `justfile` now also carries
  the `cnt` recipe (TPL-35) on every non-ESP family, so it is no longer RP-only.
- ✅ **TPL-35 `cnt run` as an alternative runner**: `.cargo/config.toml` (`app/cargo_config.toml.j2`, every non-ESP
  family) carries a commented `runner = "cnt run --chip <CHIP>"` under the active `probe-rs run` one, and the
  generated `justfile` gets a `cnt` recipe (`cargo build && cnt run`): both flash, reset and then show the defmt log
  plus live counters as they change (`cnt_cli`), without switching the project's default runner. `cnt` bumped to
  0.5 in `scripts/data/versions.toml` (macro API and the on-target buffer format, `SIGNATURE_VERSION`, are
  unchanged from 0.4; only the host `cnt_cli` version moves). Verified by regenerating and building `g0`, `g0rtt`,
  `rp2040`, `xf1` (stm32xx-hal) and `espc3` (no `justfile`, ESP keeps `espflash`/probe-rs only) of the tested matrix,
  plus their bootloaders where present.
- ✅ **TPL-44 Tested matrix as a script**: `references/frameworks.md#tested-matrix` is now data,
  `scripts/data/matrix.toml` (name, args, builds, tags: `ww`/`host`/`git`/`rtt`), and a `matrix` subcommand
  (`[NAMES|--tag T] [--jobs N] [--keep] [--bedrock PATH --ww-src PATH]`): generates each entry into a scratch
  directory, `cargo build`s the listed builds (`dev`/`release`/`bootloader`/`bootloader-nodefmt`; a `host` tag hook
  for the g0-gen-suite plan's `--host` option runs `cargo test`+`clippy` at the generated workspace root instead, no
  entry uses it yet), `rustfmt --edition 2024 --check` on every generated `.rs`, and the flip-link check
  (`_stack_start` == `.data`'s address) on every Cortex-M ELF, with a progress line per entry and a summary table
  with timings; exits 1 on a failure. `--bedrock`/`--ww-src` go to every entry except ones tagged `git` (`g0bigit`,
  which must keep the real git sources); `git`-tagged `--wire-weaver` entries get `cargo generate-lockfile` in their
  API crate first (TPL-43). `frameworks.md`, `SKILL.md` and `AGENTS.md` point at it instead of a hand-run block. Run
  against the whole matrix: the only failures are the known bugs TPL-22, TPL-23 and TPL-34.

- 🚧 **TPL-81 Flash diet of the toolchain** (decided by the person, 3 Nov 2026): `--toolchain auto` (default, not ESP)
  pins `nightly-<date>` from `scripts/data/versions.toml` with rustfmt, clippy and rust-src; `trim-paths = "all"` in
  dev and release (app and bootloader); `-Zlocation-detail=none` for release through `profile-rustflags`;
  `build-std = ["core"]` with `optimize_for_size` for the app. `--toolchain stable` keeps the old output;
  `--panic-immediate-abort` is the release profile's `panic = "immediate-abort"`. Matrix checks every Cortex-M ELF for
  home and cargo paths. portwright: 159,048 → 146,804 B (template CHANGELOG has the steps). Open: the host side of the
  panic call chain (ROB-13) in ww_report (session crash-frames).

## Device contract (`DEV`)

What every device built on bedrock should offer, so host tools (RockFace, IOWeaver, CLIs) can treat all boards the
same. WireWeaver's `ww_stdlib` already has `ww_firmware_info`, `ww_board_info`, `ww_dfu`, `ww_counters` and
`ww_log_bare_metal` trait crates to build on.

- 🚧 **TPL-28 embassy main for STM32** (`--embassy release|main`, default release): `main` takes every embassy crate
  from embassy-rs/embassy main at `embassy-main` in `scripts/data/versions.toml` through `[patch.crates-io]` (app and
  bootloader `Cargo.toml`, only the crates the project uses; `macros.j2` `embassy_patch`, `embassy_crates()`), with
  main's API in the code (`mux::Usbsel::Hsi48`, interrupt binding last in `usb::Driver::new` / `new_fs`); `release`
  prints the same block commented out. With `--wire-weaver` on a USB v1 / v4 part (`u.double_buffer`), `src/ww.rs`
  sets up double-buffered bulk endpoints through wire_weaver_usb_embassy's `usb_init_with_endpoints` (needs
  WireWeaver with it: branch s/19oct2026-ww-usb-endpoints, to land first). Builds for the tested matrix's
  `--embassy main` entries; not run on a board through the template yet (Portwright runs the same endpoints).
- ✅ **TPL-32 G0 flash prefetch, ES0548 check**: with `--framework embassy` on G0, `main.rs` sets `FLASH_ACR.PRFTEN`
  after `embassy_stm32::init` (embassy 0.6 leaves it off; main does it itself). On dual-bank G0B1 / G0C1 `memory.x`
  gets `ASSERT(__etext <= <bank 2 base>)` (`es0548_bank2()`): ES0548 2.2.10, prefetch fails on branches across the
  banks, so code reaching bank 2 fails to link instead of HardFaulting (Portwright FW-38). Checked: the ASSERT stops the
  link with its message when tightened.
- 🐛 **TPL-34 `f103` (STM32F103C8, `--wire-weaver`) no longer fits 64 KiB**: the release build overflows FLASH by
  ~1.3 KiB against WireWeaver main of 19 Oct 2026, with the template of `main` (0d6bd3a, plus the `Second::milli`
  fix it needs to compile at all) and of this branch alike; WireWeaver grew. With `--embassy main` it is 5.5 KiB, so
  that matrix entry uses the 128 KiB F103CB; since the device suite (TPL-41) the F103C8 release is 26.7 KiB over and the F103CB dev build 27 KiB over (its release fits); a 64 KiB part needs the suite trimmed (log, introspection docs) by an option. Options: a smaller default `MAX_MESSAGE_LEN`, leaving introspection out
  on 64 KiB parts, or the tested part moves to F103CB.
- 🧪 **TPL-73 lessons-in-template**: generated `AGENTS.md` links the review / bring-up / checks lists (`app/AGENTS.md.j2`);
  `DEFMT_RTT_BUFFER_SIZE` always explicit (`app/cargo_config.toml.j2`); STM32 embassy names its time driver
  (`time_driver()` in `bedrock_gen.py`) instead of `time-driver-any`. The linked `book/*.md` files land with the
  fw-checklist session.
- 🐛 **TPL-76 `g0portwright` matrix: empty pin table, `board_pins` test fails**: `docs/board/portwright_b153a-pins.md` has a header and no rows, so the generated `board_pins` test panics with "pin table not parsed". Seen on 3 Nov 2026 while running the matrix for TPL-73; unrelated to it (the same output without the TPL-73 files). Not chased.
- 🐛 **TPL-71 `l073` (STM32L073RZ, `--wire-weaver`) dev build overflows RAM**: `cortex-m-rt`'s `.uninit` section
  overflows RAM by 212 bytes under flip-link; seen in the 29 Oct 2026 matrix run, unrelated to this branch's
  pico/TPL-70 work (matrix.toml and the generated firmware for this chip are untouched here). Not chased further:
  needs the same kind of trim TPL-34 lists (log, introspection) or a smaller default to fit again.
- ✅ **TPL-43 `--wire-weaver` with `--ww-src git`: the API crate has no `Cargo.lock`**: fixed with a host workspace
  root over the API crate (`suite/Cargo.toml.j2`, the firmware excluded), as `nucleo_g0b1re_template` has; `new`
  runs `cargo generate-lockfile` there (`post_steps()`), so `#[ww_api_root]` (wire_weaver_core
  `transform/cargo_source.rs`) finds the git dependencies. Found building `g0bigit` (23 Oct 2026).
- 🧪 **TPL-36 `just setup` in every generated project**: `scripts/setup.py` (`app/setup.py.j2`, run with uv, stdlib
  only) sets up a fresh Arch, Ubuntu / Debian or Windows (winget) PC: build tools, rustup with the toolchain, targets
  and components of `rust-toolchain.toml` (Xtensa: espup's `esp`), probe-rs (its installer), and per answers
  flip-link, espup, espflash, cnt, ww; the probe's udev rule (probe-rs's rules file; checked by the probe's ids per
  family; probe-rs's rules file pinned to a commit) or the ST-LINK driver on Windows. Before it changes anything it
  prints its plan, naming every installer script it fetches and runs. Root steps are printed, `--root` runs them,
  `--check` reports what is missing, `--no-probe` leaves the probe out (CI), `--skip TOOL` one step. A root `justfile` with `setup` is now generated for every target
  (RP's `flash-bootsel` moves into it, `cd firmware` with `--wire-weaver`). Built first in nucleo_g0b1re_template
  (its TPL-10), run there in an Ubuntu 24.04 container; `ww` from git needs a recent wire_weaver. No git
  hooks step: it comes with the hooks (TPL-37) and chains to the hooks a repository already has.
- 🧪 **TPL-37 Template suite: the host side next to the firmware** (`--host`, needs `--wire-weaver`; what
  nucleo_g0b1re_template proved): `suite_files()` / `suite_context()` and `scripts/templates/suite/`: a root `justfile`
  for building, flashing and checking all of it (probe-rs / cnt recipes with the probe, `api-check`, `hooks`, `logo`,
  `setup`), `.github/workflows/ci.yml` (lint, test, firmware and bootloader build, evolution check) and `setup.yml`,
  `scripts/rename.py`, README (board prose from the preset), AGENTS (layout and procedures before the upgrade
  section), FEATURES and CHANGELOG skeletons from the options, LICENSE, `docs/logo/` (Typst, board name and chip label;
  `typst` runs when on PATH) and `docs/board/` with `--board`. `--cli-name` names the CLI and its env prefix. The host
  crates (`suite/{client,cli,py}/`, from G0 cc1c30b): `<name>_client` (typed methods for the device items the answers
  have, one `Error`, `Probe` over RTT or `Usb` by VID:PID and serial), `<name>_cli` (clap, anstream colour, dynamic
  completion with live probe serials or USB devices, `--version` from `build.rs`; info, led, label, last-reset,
  firmware, board, uid, variant, counters, log -f, settings, boot, dfu, report), `<name>_py` (PyO3 + maturin, uv,
  examples, pytest). The G0 answers regenerate G0's host crates modulo wording and reflow; the matrix's `--host`
  entries pass cargo test, clippy and `just test-py`. Not run against a board through the template yet.
- 🧪 **TPL-41 Device suite in firmware and API**: every `--wire-weaver` firmware serves the device contract as
  nucleo_g0b1re_template (cc1c30b) does, with the items the answers allow (`suite_context()` `s.dev`): the API crate
  (`ww/api/src/lib.rs.j2`) has `device: Device` with `firmware`, `last_reset` (crash capture), `board`, `uid`,
  `label` and `settings` (`--settings`, `led_at_boot`), `counters`, `log` (`--log defmt`: ww_defmt_logger, RTT tee),
  `variant` (STM32 DBGMCU_IDCODE + FLASH_SIZE, revisions from `stm32.toml` `[variant.<dev_id>]`; RP: TPL-55), `boot`
  and `dfu.node` (bedrock_rom_boot on G0 / single-core H7 without `--bootloader`, needs `--log defmt`; RP: TPL-56); the
  firmware
  `src/ww.rs`, `src/ww/device.rs`, `src/log.rs`, `src/boot.rs`; the boot word is taken out of cnt's BKPSRAM
  (`memory.x`, `CNT_BKP_BUFFER_SIZE_WORDS`). The G0 answers with `--board nucleo_g0b1re` regenerate G0's
  `firmware/src` byte for byte (that firmware runs on the board). Builds for the tested matrix's `--wire-weaver`
  entries but the 64 KiB F103C8 (TPL-34); parts under 64 KiB RAM get a quarter of the log buffers. The H7, RP and
  nRF code (uid, variant, rom_boot on H7) has not run on a board yet.
- 🧪 **TPL-53 CAN: FDCAN channels as `can[]`** (`--can board|LIST|none`, default none; `resolve_can()`): embassy
  STM32G0 / H7 with `--wire-weaver`, `--log defmt`, `--counters`; ported from B135 (`b135_fw/src/{can.rs,ww/can.rs}`,
  `b135_client/src/can.rs`). Channels from the preset's `[[can]]` (`instance`, `tx`, `rx`, `transceiver`,
  `standby`, `standby_active`, `fdcansel`) or a list `FDCAN1:PD1,PB8,stby=PC13,FDCAN3:PG9,PD12`, checked in
  stm32-data. Firmware `src/can.rs` (`app/src/can.rs.j2`: mcan from git or `--mcan-src`, a CAN task on an
  `InterruptExecutor`, queues and transmit credit per channel, bus-off recovery, standby pin held inactive; H7 kernel
  clock PLL2_Q 80 MHz unless `fdcansel`, two instances at most on `Controller::h7_half`) and `src/ww/can.rs`
  (`ww_can_bus::Can`: the six required items plus set_mode, recover, tx_abort, protocol_status, set_filters), the
  HAL-free logic in `bedrock_can` (DEV-17). With `--host` the client's `can` module, CLI `can status|configure|send|dump`,
  Python `can_*`, `examples/can_loopback.py` and README "CAN" with an internal-loopback test. Matrix run 28 Oct 2026:
  `g0can` (STM32G0B1CE, FDCAN1 PD1 / PB8, standby PC13) and `h7can` (STM32H725IG, FDCAN1 + FDCAN3) pass every step
  (dev, release, flip-link, host test, clippy, fmt, Python); non-CAN output unchanged. Not yet: a run on hardware
  (the loopback test first), G0 filter elements (mcan has none on G0: only the global filter), ES0491 2.22.3 (DAR
  transmission lost on arbitration, the `one_shot` option) not worked around, other families, the optional
  `ww_can_bus` items (tx_events, bus_errors, bus_load, transceiver, termination, ...).
- 🧪 **TPL-54 USB high speed through a ULPI PHY on H7**: `--usb-phy ulpi` (default `fs`) puts WireWeaver's USB on
  `USB_OTG_HS` with an external ULPI PHY: `stm32_usb()` takes its 12 pins from stm32-data (the preset's `[usb] ulpi =
  { NXT = "PH4" }` where there are several), `src/ww.rs` calls embassy-stm32 0.6 `usb::Driver::new_hs_ulpi` with
  512-byte bulk packets and `UsbTimings::hs_higher_speed()`; the preset's `[clock] usb = true` says its snippet sets
  the USB kernel clock (PLL3Q 48 MHz, which embassy checks also with a ULPI PHY), else HSI48 + CRS as for FS. Embassy
  STM32 release only (`--embassy main` refuses). Matrix `h7ulpi` (H725, NXT on PH4, HSE bypass + PLL3Q preset) builds;
  ES0491 Rev 9 has no device-mode OTG_HS erratum (`references/errata.md`). Not run on a board yet (Portwright).
- 🧪 **TPL-52 Silicon revisions that can grow**: the API's `SiliconRevision` (`ww/api/src/lib.rs.j2`) has `Unknown`
  first and the errata sheet's revisions in its order after it (`stm32.toml` `[variant.<dev_id>]` `revisions`, quoted
  from the sheet's Table 2 "Device variants"), `ww_repr = unib32`, catch-all `Newer(u32)`, the raw `rev_id` beside it:
  a revision added later is appended, an additive API change. The matrix's `api-evolve` build (`matrix_api_evolve()`)
  regenerates the API with one more revision and runs `ww api check`: at the end compatible, in front breaking. Needs a
  `ww` from wire_weaver 668483bd or newer (EVO-10, the checker knows the catch-all).
- 🐛 **TPL-85 `api-evolve` fails for `g0usb` and `h743`**: `ww api check` (ww 0.5.2) refuses the revision added at the
  end (`SiliconRevision::Next added, which needs a new wire revision: w1.1 or later`). `matrix_api_evolve()` bumps only
  the crate's patch version, not `[package.metadata.wire_weaver] wire`.
- 🧪 **TPL-55 Chip variant on RP**: `device.variant` of an RP2040 / RP2350 `--wire-weaver` firmware
  (`variant_context()` kind "rp", `RP_VARIANT` in `bedrock_gen.py`): `Variant { part, rev_id, rom_version, revision,
  package }` from SYSINFO CHIP_ID (PART, REVISION), the bootrom's version byte at 0x00000013 and, on RP2350, PACKAGE_SEL
  (`Package::A` QFN-60, `B` QFN-80; an RP2354 reads as its RP2350 package). The revision comes from the bootrom version,
  since CHIP_ID.REVISION can't tell all of them apart: RP2040 B0 / B1 / B2 = bootrom 1 / 2 / 3 (RP2040 datasheet 2.8),
  RP2350 A2 / A3 / A4 = bootrom 2 / 3 / 4 (RP2350 datasheet appendix C; A3 and A4 both REVISION 3).
  `SiliconRevision` grows by appending as TPL-52 (`from_rom_version`). With `--host` the client, CLI `variant` (`RP2350
  rev A4 (bootrom 4), QFN-60 (RP2350A)`), Python `variant()` and the README follow. Built in the matrix (`rp2040h`,
  `rp2350h`), not run on a board yet.
- 🧪 **TPL-56 Boot and update node on RP**: `device.boot` and `device.dfu.node` of an RP `--wire-weaver` firmware
  without `--bootloader` (needs `--log defmt`, `rp_boot()`): `reboot(Updater)` resets into BOOTSEL through
  `embassy_rp::rom_data::reset_to_usb_boot` (the RP2350 ROM's `reboot()` with a 10 ms delay, RP2350-E30), 50 ms after
  the reply (`src/boot.rs`, as usb_io_fw's b200_usb_io `reboot_task`); the state is always `Confirmed`, `confirm` is
  `Ok`, `revert` `Unsupported`, the node `Profile::InPlace` (bedrock_rom_boot's `dfu` answers, no family feature). The
  USB serial is `device.board`'s, which the RP2350 ROM reports in BOOTSEL too, so `ww dfu rp flash` (wire_weaver
  CLT-21) follows the board there. With `--host` the client, CLI `boot` / `dfu`, Python and README say BOOTSEL. Built
  in the matrix (`rp2040h`, `rp2350h`), not run on a board yet; whether the RP2040 ROM's serial matches (the flash
  chip's id) is not in its datasheet.
- 🧪 **TPL-57 The LED breathes on RP PWM**: `--led-mode auto` breathes on embassy RP too (`rp_led_pwm()`: every GPIO
  has a PWM slice channel, GPIO n is channel A when even, slice `(n >> 1) & 7` below GPIO 32 and `8 + ((n >> 1) & 3)`
  above on RP2350B, as embassy-rp's `impl_pin!` table). `src/led.rs` (`app/src/led-rp.rs.j2`, after usb_io_fw's
  `b200_usb_io/src/led.rs` and `b200_board/src/led.rs`): embassy-rp `Pwm` at about 2 kHz (TOP 0xffff) through
  `bedrock_led` mono, the same `led_task`, `led_at_boot`, `leds: ww_indication::Indication` and host side as TPL-39;
  the breath follows shared time with TPL-50. New option `--led-active high|low` (default high; `low` inverts the PWM
  output or the GPIO level, for an LED from 3V3 to the pin; RP only, TPL-67). Matrix: every embassy RP entry on GP25,
  `rp2350bled` (GP38, slice 11, active low), `rp2040gpio` (`--led-mode gpio --led-active low`). Matrix run 28 Oct 2026, all 12 RP entries pass. Not run on a board.
- 📋 **TPL-67 `--led-active low` outside RP**: the option refuses on STM32 (embassy `SimplePwm` /
  `ComplementaryPwm` output polarity, the HAL crates' GPIO), nRF and ESP; boards with an LED from 3V3 to the pin
  invert by hand there.
- 🧪 **TPL-39 The LED breathes on its timer channel** (`--led-mode auto|breath|gpio`, default auto): `led_pwm()`
  finds the LED pin's `TIMx_CHy` / `CHyN` and AF in stm32-data (`peripherals[].pins`; a plain channel before a
  complementary one, a general-purpose timer before TIM1 / TIM8) and names embassy's time driver off that timer
  (`time-driver-timN` from `TIME_DRIVERS`, never `-any`, which may take the LED's timer). `src/led.rs`
  (`app/src/led.rs.j2`): `SimplePwm` at 1 kHz, or `ComplementaryPwm` for CHyN, through embedded_bedrock's
  `bedrock_led` (mono, `embassy`), a 3 s breath by default, `led_on` / `led_off` hold it solid on / off, the
  `led_at_boot` setting starts it solid on. With `--wire-weaver`: `leds: ww_indication::Indication` in the API (mode,
  brightness, identify; `src/ww/leds.rs`), with `--host` the client's `leds_mode` / `brightness` / `identify`, the
  CLI's `leds show|mode|brightness|identify`, Python's `leds_mode`, `brightness`, `identify()` and a README "LED"
  section. A pin without a channel, `--framework` other than embassy and nRF / ESP (PWM not wired yet) keep the
  plain GPIO output (`new` says so); `--led-mode breath` refuses there. RP: TPL-57. The G0 answers with `--board nucleo_g0b1re`
  regenerate nucleo_g0b1re_template's FW-10 / API-4 leds part (v0.1.7, a182dbc); the clock is TPL-40. Builds
  for the tested matrix (`g0brd` PA5 TIM2_CH1, `g0ledn` PF1 TIM15_CH1N, `h7ledpb0` PB0 TIM3_CH3, `h7ledpe1` and
  `g0ledgpio` without a channel, `g0ledoff`, and every embassy STM32 entry on PB14; full run 24 Oct 2026: only the known TPL-22, TPL-23, TPL-34 fail); ran on a board only as G0's own
  firmware.
- 🧪 **TPL-40 Clock sync: `clock` steered by the host** (`--clock-sync auto|on|off`, default auto: with
  `--wire-weaver` on embassy STM32; `clock_sync()`): the firmware serves `clock: ww_timebase::Clock` through
  embedded_bedrock's `bedrock_sync` (`ClockServer`, U32 µs, no sync line), as nucleo_g0b1re_template FW-11 / API-4 /
  HOST-6 / PY-3 (v0.1.7, a182dbc). `src/sync.rs` holds the static shared clock (`Config` locks within 10 ms over
  RTT, bedrock_sync's 2 ms default over USB), `src/ww/clock.rs` the handlers (`clock.steer` async for its
  `time_map` point, `clock.info` names the time driver's timer), the LED's breath and blink follow shared time
  (`run_with`) where it breathes. API crate `ww_impl!(clock: ww_timebase::Clock)`; with `--host` the client's
  `src/sync.rs` (`clock_steering`, `wait_clock_locked`, `clock_check`, `clock_line`; `leds` beside it, `leds.rs`
  without the clock), the CLI's `clock [--watch N] [--timeout S]`, Python's `wait_clock_locked()` / `clock_check()`
  and `examples/clock.py`, README "LED and clock" (a preset's `readme-clock.md` adds what was measured on that
  board). The G0 answers with `--board nucleo_g0b1re` regenerate G0's clock parts byte for byte (firmware, API,
  client, CLI, Python, README). Matrix: `g0brd` (RTT), `g0usbh` (USB), `g0clkgpio` (clock without the LED's
  breath), `g0clkoff` (`--clock-sync off`), `l4clk` (Cortex-M4) and every embassy STM32 `--wire-weaver` entry.
  Matrix run 24 Oct 2026 (`--tag ww`, 48 entries): all pass but the known TPL-34 (f103 release); `g0brd` / `g0board`
  need `boardmap` on PATH for the pin table their `board_pins` test reads. Ran on a board only as G0's own firmware.
- ✅ **TPL-51 API evolution check requires the current version's snapshot** (wire_weaver EVO-12, 94a6b3a2):
  `tests/evolution.rs` calls `Check::require_current(true)` instead of `strict(true)` (TPL-38), failing until the
  version in the API crate's `Cargo.toml` has its own snapshot in `api_snapshots/` matching the source — the gap
  that let nucleo_g0b1re_template 0.1.5 ship API 0.2.0 without `..._0_2_0.ron`. `just api-save` now saves (or
  refreshes) the current version's snapshot by running the same test with `WW_API_SAVE=1`
  (`cargo test -p <api> --test evolution --config "env.WW_API_SAVE.value='1'"`, cross-shell on Windows too)
  instead of shelling out to `ww api save`, so saving needs no `ww` install. README "Changing the API", AGENTS.md,
  `scripts/rename.py` and the pre-commit hook message updated to match. Matrix run 25 Oct 2026 (`--tag ww`, 48
  entries): all pass but the known TPL-34; a scratch project's deliberate API change without a new snapshot was
  confirmed to fail `.githooks/pre-commit`. The matrix itself regressed after this landed (every `--host`
  `--wire-weaver` entry failed `host-test` on a fresh project's missing snapshot): fixed, see TPL-65.
- ✅ **TPL-65 Matrix regression from TPL-51's `require_current`**: every `--host` `--wire-weaver` matrix entry
  (g0brd, g0board and the rest) failed `host-test` on a freshly generated project with no API snapshot, on a PC
  without `ww` on PATH — `new`'s `post_steps` already runs `ww api save` right after generation when `ww` is there,
  so the gap only showed up where it is missing. `matrix_run_entry` now runs `just api-save` first for such an
  entry regardless, as `new` already tells a user without `ww` to; it only refreshes an existing snapshot where
  `ww` already made one, so this is harmless on either kind of PC.
- ✅ **TPL-66 `sort_uses` ordered two brace-group `use` lines of one path unlike rustfmt**: two `use a::{...}` lines
  of the same path compared equal in `sort_uses`, so it kept the templates' emission order; rustfmt orders them by
  their items. Seen on a board preset's clock (`use embassy_stm32::rcc::{Hse, ...}` next to
  `use embassy_stm32::rcc::{Hsi48Config, mux}`) failing the matrix's `cargo fmt --check` (found while building the
  B129A CANnify preset, TPL-58).
- ✅ **TPL-68 `can_task` signature unlike rustfmt without a standby pin on G0**: `src/can.rs` always wrapped the
  task's parameters, but with no `stby=` pin and no H7 layout they fit in 100 columns and rustfmt keeps them on one
  line (`--can FDCAN1:PD1,PB8` failed `rustfmt --check`). Fixed in `templates/app/src/can.rs.j2`; matrix `g0canhw`.
- 🧪 **TPL-50 Clock sync on RP and nRF**: RP done, nRF open. `clock_sync()` turns `clock` on with `--wire-weaver`
  on embassy RP too: the same `src/sync.rs` / `src/ww/clock.rs` as TPL-40 (`bedrock_sync`'s `embassy` feature is
  chip-independent), `clock.info` names embassy-rp's time driver timer (`TIMER` on RP2040, `TIMER0` on RP235x,
  embassy-rp `time_driver.rs`), bedrock_sync's 2 ms lock tolerance over USB; the LED breathes on shared time (TPL-57).
  Matrix: every RP `--wire-weaver` entry (`rp2040h`, `rp2350h`, `rp2040pins`, `rp2350bled`, `rp2040gpio` without
  the breath), `rp2350clkoff` (`--clock-sync off`). Not run on a board: USB round trips on embassy-rp unmeasured.
  nRF: `--clock-sync on` still refuses (embassy-nrf's RTC time driver, its source name and a board check).
- 📋 **TPL-47 `device.boot` / `dfu` without defmt**: `rom_boot_family()` leaves boot out unless `--log defmt`
  (`src/boot.rs` logs defmt values); `--log rtt` / `none` firmware on G0 / H7 could have it too.
- 🧪 **TPL-46 `--pins`: `ww_pin_diag::PinDiag` beside the device suite**: `--pins board|LIST|none` (`resolve_pins()`;
  the `nucleo_g0b1re` preset answers `board`) serves `pins` in the API as nucleo_g0b1re_template FW-12 / TPL-11
  (467f889) does: `board` takes every pin the preset's boardmap TOML marks free (no `[pins]` role or role `free`,
  the same rule as boardmap's pin table), minus the LED, USB DP / DM and SWD, named as there, plus the preset's
  `[pins.read_only]` (role `shared` only); without a preset an explicit list `PA0,PB3,PC13:ro`, checked against
  stm32-data's package pins. Firmware `src/pins.rs` (analog until a host sets or reads a pin, `release_all` on a
  link drop), `ww.rs` / `ww/device.rs` / `main.rs` parts, the API's `ww_impl!(pins: ...)`; host side `just pins`
  (`ww pins tui`, over RTT with `--rtt CHIP --probe`, over USB `--api`, with the board map as preset when there is
  one), README "Pins" (the preset's `readme-pins.md` adds the board part and a jumper test), the bare board's pin
  test plan in `docs/board/`, and with a pin table the client test `tests/board_pins.rs` that checks the list
  against it. The G0 answers with `--board nucleo_g0b1re` regenerate G0's `firmware/src`, `firmware/Cargo.toml`,
  the client test, the pin test plan and the README section byte for byte (that firmware passed `ww pins test` on
  the board); matrix entries `g0board`, `g0pinsh` (list, USB, `--host`), `g0pinsrtt` (list, no `--host`) and
  `h7pins` build. Embassy on STM32 with `--log defmt` only; the H7 code has not run on a board.
- 🧪 **TPL-48 `--pins` on RP and nRF**: RP done, nRF open. `resolve_pins()` takes RP pin names `GP0`..`GP29`
  (`GP47` on RP2350B), never the LED; SWD and USB have pins of their own. `src/pins.rs` (`app/src/pins-rp.rs.j2`) on
  embassy-rp's `Flex`: "analog" is the disconnected state (input buffer off, no pulls, output off; `Pins::new`
  disconnects every pin, since `Flex::new` turns the input buffer on), weak drive 2 mA, normal 4 mA. RP2350-E9
  (RP2350 datasheet appendix D.5.1, "Increased leakage current on Bank 0 GPIO when pad input is enabled", affects A2,
  fixed in A3: an input-enabled pad holds itself at about 2.2 V against the pull-down) is handled on every RP235x as usb_io_fw's `b200_board/src/pin_diag.rs` does: a
  pulled-down input keeps the input buffer off and a read turns it on, waits, reads and turns it off again. A board
  preset's map defaults its pin nets to `^GP\d+$` on RP (none exists yet). Matrix: `rp2040pins`, `rp2350bled`
  (pins above GP29). Not run on a board. nRF: `resolve_pins()` still dies (embassy-nrf's `Flex`, its pin names).
- 📋 **TPL-49 `--pins` without embassy**: the STM32 HAL crates (`stm32-hal2`, `stm32xx-hal`) and bare firmware have no
  `pins.rs` yet (it is written against embassy-stm32's `Flex`); `--wire-weaver` there serves the device suite only.
- ✅ **TPL-38 API evolution check**: every `--wire-weaver` API crate gets `tests/evolution.rs`
  (`wire_weaver_evolution`, require_current since TPL-51: the API's current version needs its own snapshot),
  `just api-check` / `just api-save`, the CI step, and `.githooks/pre-commit` installed by `scripts/hooks.py`
  (`just hooks`, also a `just setup` step): chained after the hooks already in `.git/hooks/`, never
  `core.hooksPath`. The first snapshot is wire_weaver's format, so `new` says to run `just api-save`.
- ✅ **TPL-45 Board presets and the probe by VID:PID**: `--board PRESET` (`scripts/data/boards/<preset>/`:
  `preset.toml` with `[answers]`, `[board]`, `[readme]`, `[logo]`, `[clock]` (a Rust snippet for `main.rs`),
  `[boardmap]`, plus the README board sections and the boardmap TOML and geometry for `docs/board/`); answers layer
  parser defaults < preset < `--answers` < flags. First preset `nucleo_g0b1re` (the boardmap example moved here from
  `bedrock_board/examples/`). `--probe VID:PID` (default the preset's, else the family's on-board probe) goes into the
  cargo runner, every probe-rs / cnt recipe and setup.py's udev check; the serial from `<CLI>_PROBE` (env or `.env`).
  A preset's store_true answer can't be turned off by a flag: edit the answers.
- 🧪 **TPL-58 Board preset `b129a_cannify`**: B129A CANnify Micro HV Pico-Lock (STM32G0B1CET6 LQFP48, rev A) in
  `scripts/data/boards/b129a_cannify/`: answers (WireWeaver over its own USB-C, settings, counters, backup counters,
  host crates, CLI `cannify`, `--pins board`, probe `0483:374b` for an ST-LINK on J2), the 12 MHz HSE through the PLL
  to 64 MHz with the FDCAN kernel on the HSE (as mcan's `hil/b129`), the LED D14 on PB14 (TIM15_CH1 breathe), ROM
  boot over J3, the board map from the KiCad board (`boardmap extract`, MAP-10 pin names) and README board sections.
  `[board] maker` (the README's link text, was a fixed "ST") and `[readme] reset_how` are new preset keys; board
  README pieces take `{api}`. Matrix entry `g0cannify`; generated as cannify_micro_template (public,
  romixlab/cannify_micro_template). Open hardware notes (a hobby board: landed without them, not a blocker): which
  ST-LINK sits on J2 (VID:PID), flash, the README's device steps, ROM boot over J3, the pin test of a bare board
  (`--save`), the ES0548 read for HSE / PLL / USB on the silicon revision fitted. CAN (FDCAN1 TX PD1, RX PB8, STB
  PC13 low) comes in with TPL-53 through a template upgrade of cannify_micro_template.
- 🧪 **TPL-60 Board preset `portwright_b153a`**: Portwright B153A (STM32G0B1CET6 LQFP48, rev A, Main variant: USB2512B
  hub) in `scripts/data/boards/portwright_b153a/`: answers (WireWeaver over the MCU's own USB behind the hub, settings,
  counters, backup counters, host crates, CLI `portwright`, `--pins board`, probe `1366:0101` for a J-Link on the
  receptacle's SBU), HSI16 through the PLL to 64 MHz (USB on HSI48 + CRS), the LEDs LD101 red PF0 (TIM14_CH1) and
  LD102 green PF1 (TIM15_CH1N) with the time driver on TIM4, PA4 high for the hub's SDA pull-up (`[[init]]`), the hub
  bring-up in `[bring_up]` (RESET_N on PC13 driven from RTC_OUT1 so it holds through a reset, as portwright FW-46;
  usb251xb config over I2C2 PB10 / PB14 with port 2's D+ / D- swap; kept when RTC_CR shows it running), VID:PID
  c0de:cafe (wire_weaver's default), the analog PA7 button / slide switch documented (no digital button), ROM boot,
  the board map from the KiCad board (MAP-12) and README board sections. Matrix entry `g0portwright` (passes, with
  `g0cannify` and `g0board` unchanged); `portwright_template` generated from it (session folder for now, no remote yet):
  `just test`, `just lint`, the firmware build and `just board` pass. Probe: nothing attached on one of our PCs (29 Oct
  2026: no USB devices, no probe-rs), so the J-Link or second Portwright on the SBU is still to be found. Hardware (🧪,
  never through the Portwright J-Link): flash, the README's device steps, the hub kept through `boot reboot --updater`
  into the ROM's DFU, the pin test of a bare board (`--save`).
- 🧪 **TPL-63 Board preset `pico2`**: Raspberry Pi Pico 2 (RP2350A, 4 MB W25Q32RV flash) in
  `scripts/data/boards/pico2/`: answers (WireWeaver over its own micro-USB, settings, counters, CLI `pico2`,
  `--pins board`, probe `2e8a:000c` for a Raspberry Pi Debug Probe on J2, the family default), `[pins]` taking GP23
  (SMPS mode), GP24 (VBUS sense), GP25 (the LED D2) and GP29 (VSYS/3 ADC) out, the RP2350-E9 pull-down workaround
  (generic since TPL-48, no preset code needed), BOOTSEL / PICOBOOT boot through TPL-56 (no `--bootloader`: that is
  embassy-boot's A/B scheme, a different thing). Raspberry Pi publishes no Pico 2 PCB/Allegro/KiCad file (board
  layout is officially the same as the original Pico/Pico H, raspberrypi.com Pico-series documentation): the board
  map geometry is Raspberry Pi's own public Pico (R3) Allegro file (imported with kicad-cli on one of our PCs,
  GPIOn/GPIOn_ADCn nets renamed to GPn), J0's single 40-pad footprint split into J0L/J0R so the connector background
  (`draw_connector`) does not cover the whole board; electrical facts (pin functions, VBUS/SMPS/ADC wiring) come
  from the Pico 2 Datasheet RP-008299-DS-3 instead, cross-checked against it. Matrix entry `rp2350pico2`; generated
  as pico2_template (repo and GitHub visibility: Roman's call, publishing waits on his review). Three generator
  gaps fixed on the way, all RP-board-preset-generic (TPL-62's pico preset hits them too): a board preset on RP
  needs its own `[board] pin_nets` (boardmap's own default is STM32's `P[A-K]n`; `bedrock_gen.py`'s `--pins board`
  picks the RP pattern by chip family on its own, boardmap the Rust tool does not, so the pin table came out empty
  without it); `client/tests/board_pins.rs.j2`'s parser only matched `` | `P `` pin-table rows (STM32) and only
  split `NAME: CAPS` (STM32), not RP's `` | `G `` rows or `NAME = PIN_n: CAPS`; `suite/py/src/lib.rs.j2`'s `blink()`
  wrapper was always the multi-line form, which only happens to be what rustfmt wants for a long enough board
  accessor name (`pico2` is short enough that rustfmt collapses it to one line) — now a length check picks the
  right form. Open hardware notes (parked for Roman's review, never the Portwright J-Link): flashing over
  BOOTSEL and the Debug Probe, the README's device steps, the pin test of a bare board (`--save`), the SWD / debug
  connector's physical style (Pico 2's datasheet says it may differ from the R3 board the geometry is taken from).
- 🧪 **TPL-59 Board preset `b135b`**: B135B FDCAN ISO USB (STM32H725IGK6 TFBGA176+25, 1 MiB single bank, rev B) in
  `scripts/data/boards/b135b/`: answers (WireWeaver over USB high speed through the USB3315 ULPI PHY, `--usb-phy
  ulpi` with NXT on PC3, DirectSMPS, settings, counters, backup counters, host crates, CLI `b135`, `--pins board`,
  `--can board`, probe `1366:0101` for a J-Link on the Tag-Connect J202), the 24 MHz HSE bypass clock tree of
  vb135_fdcan_iso_usb_fw (PLL1 520 MHz at VOS0, PLL2 Q 80 MHz FDCAN, PLL3 Q 48 MHz USB), the RGB LED D201 lit low
  (PC7 / PC6 TIM3, PH13 TIM8_CH1N), the button SW201 read on PE1 (BOOT0), init pins (PH3 the PHY's reset high, PH5
  the HS / FS mux low, the termination relay's PC13 / PE4 low), `[[can]]` FDCAN1 PB9 / PB8 (ADM3050E) and FDCAN3
  PG9 / PD12 on J203, ROM boot through bedrock_rom_boot (H7) with DFU over J301 at full speed, the board map from the
  KiCad board (MAP-11) and README sections with the ES0491 errata that touch the board (2.2.5, 2.2.6, 2.22.1-3).
  The termination relay K501 is documented, not driven: `can[]` has no terminator yet. Matrix entry `h7b135b`;
  generated as b135_template (not published yet). Open hardware steps: flash through the J-Link, the README's device
  steps (USB HS enumeration, `info`, LEDs, SW201), ROM boot and DFU over J301, both CAN channels on a bus, the pin
  test of a bare board (`--save`), the silicon revision fitted (DBGMCU REV_ID) against ES0491.
- 🧪 **TPL-61 Board preset `report_b200a`**: B200A rePort (RP2350B QFN-80, 512 KiB BY25Q40, 12 MHz crystal, rev A)
  in `scripts/data/boards/report_b200a/`, facts from `hw/b200_pinsmith/doc/hw_b200a.md`: WireWeaver over its own
  USB-C (product `rePort`), D102 on GP38 active low breathing on PWM slice 11A (TPL-57), SW101 on GP22 as
  `buttons.sw101` (pressed high, internal pull-down, RP2350-E9 read), `[bring_up]` latching the 595 chain's safe
  word before its outputs are enabled (EXP.~OE has no pull-up on rev A; usb_io_fw's chain.rs is the model), settings
  in the last four 4 KiB sectors (0x7c000, as usb_io_fw's `b200_board/src/flash.rs`, TPL-25), boot and dfu through
  BOOTSEL (TPL-55, TPL-56; by hand: J103 pin 5 to pin 6 while plugging in), the shared clock (TPL-50), `--pins
  board` on the MCU sides of the translators, the SD lines and SYNC with GP1, GP26, GP30, GP33, GP36, GP39 read
  only (TPL-48), the board map from the KiCad 10 board (`boardmap extract --pin-names`, MAP-1 enclosure outline).
  `[bring_up] what` is a new preset key (the generated FEATURES row). Matrix entry `report`; generated as
  report_template. Open hardware steps: which probe sits on J101 (VID:PID; 2e8a:000c assumed), flash, the README's
  device steps, BOOTSEL by `boot reboot --updater` and by J103, the pin test of a bare board (`--save`), the
  stepping fitted (`variant`, BOM orders A4), the button with the E9 read. Not done: the RP2350's own regulator
  left on (VREG_LX unconnected; the datasheet's "approximately 400 µA until it's shut down" by VREG HIZ). B200B
  (mid-Nov 2026) gets a revision of the preset.
- 🧪 **TPL-62 Board preset `pico`**: the Raspberry Pi Pico (R3), RP2040, 2 MiB W25Q16JVUXIQ, in
  `scripts/data/boards/pico/`: answers (WireWeaver over the board's own USB, settings, counters, the host crates
  with the CLI `pico`, `--pins board` on GP0-22/26-28, probe `2e8a:000c` for a Raspberry Pi Debug Probe on the
  unpopulated 3-pin SWD header), GP25 breathing on PWM slice 4 channel B (TPL-57), variant from the bootrom version
  (TPL-55), boot and dfu through BOOTSEL (TPL-25, TPL-56), clock sync on embassy-rp's TIMER (TPL-50), the board map
  from Raspberry Pi's public Pico R3 design files (Allegro `.brd`, imported with `kicad-cli pcb import` on another
  PC; its net names (`GPIO0`, `GPIO26_ADC0`, ...) renamed to `GP0`.. with `boardmap extract --rename`, MAP-13; the
  importer's one footprint for both castellated edges split by hand into two, `H1` / `H2`, so each edge gets its
  own label column) and README board sections. `[pins]` marks GP23 (the RT6150 regulator's mode select), GP24
  (VBUS sense) and GP29 (VSYS/3 on ADC3) `taken`, besides the LED (GP25); no user button (BOOTSEL only, wired to
  the flash's chip-select, not a GPIO) and no CYW43 (that is the Pico W, not this preset). Matrix entry `pico`;
  generated as pico_template (public is Roman's call, pending the G0 review). Hardware notes, parked for Roman: the
  Debug Probe's actual VID:PID (`2e8a:000c` is Raspberry Pi's documented default, unconfirmed on this board), flash
  and the README's device steps, BOOTSEL / PICOBOOT update over USB, the pin test of a bare board (`--save` against
  `pico-pins-test.toml`).
- ✅ **TPL-72 `device.board.set_reworks` omitted**: wire_weaver STD-98 adds the optional
  `BoardInfo::set_reworks`; the generated `ww.rs.j2` adds it to `omit` next to `device.board.REWORKS` (neither is
  served), so generated firmware keeps building once STD-98 lands on wire_weaver main. Verified by regenerating a
  firmware from `bedrock_fw.json` and diffing the rendered `omit` list; `rustfmt --edition 2024 --check` passes on
  it. The tested matrix (`uv run bedrock_gen.py matrix`) wasn't run: it builds every preset, and hit an unrelated,
  pre-existing exact_units git-HEAD / wire_weaver_core incompatibility in every downstream repo this was checked
  against (vb135_fdcan_iso_usb_fw, portwright, portwright_template), unrelated to this change.
- 📋 **TPL-64 USB configured marks the boot healthy**: with `--ww-transport usb` and ROM boot, the generated
  firmware never calls `bedrock_rom_boot::usb_configured()`, so `healthy_task` always waits the full 10 s; call it
  when the USB device is configured (wire_weaver_usb_embassy's state).
- 🐛 **TPL-69 H7 firmware does not report a supply locked by the ROM bootloader**: ROM bootloader versions before
  V9.3 (AN2606) leave PWR_CR3 locked in its reset state (SMPS and LDO) when they jump to the application, and
  PWR_CR3 takes one write per power-on, so a `--supply-config DirectSMPS` firmware started from the ROM (ROM boot,
  `boot reboot --updater`, TPL-41) runs on SMPS + LDO until a power cycle without saying so (embassy-stm32 does not
  check the write). Harmless where VDDLDO, VCAP and VFBSMPS share a net (B135B), wrong elsewhere. Read PWR_CR3 back
  before `embassy_stm32::init`, pass embassy what it holds, log and count the mismatch, as vb135_fdcan_iso_usb_fw's
  `b135_fw/src/clocks.rs` `supply_config()` does. Found on the B135B preset (TPL-59).
- 🐛 **TPL-79 Chip variant read right after its RCC enable**: `app/src/ww/device.rs.j2`'s STM32 `variant()` sets
  `RCC_APBENR1.DBGEN` and reads `DBGMCU_IDCODE` on the next line, without reading the enable back first; the first
  access can reach the DBGMCU before its clock does. Found by bedrock-lint EXT-12 (LINT-11) on a generated G0
  `--wire-weaver` firmware; `src/init.rs` does it right (`let _ = rcc.apbenr1().read();`).
- 🐛 **TPL-80 `--bootloader` on ECC flash reads the embassy-boot state raw**: on G0 / H7 (and the other ECC parts of
  TPL-26) `main` builds the updater on a plain `Flash::new_blocking`; a power cut during `mark_booted()` /
  `mark_updated()` leaves a word with a double ECC error in the state partition, which is an NMI (G0) or a BusFault
  (H7) when it is read at the next boot. Wrap the flash in `ww_ecc_flash::EccSafeFlash` (with `on_nmi()` in the G0
  NMI handler) as `src/settings.rs` does. Found by bedrock-lint FLS-1 (LINT-11) on generated `g0` and `h7app`.
- 🧪 **TPL-82 `--usb-stack bedrock`**: with `--wire-weaver` on a USB v4 part with 32-bit USB SRAM (G0B1 / G0C1 first),
  generate `src/ww.rs` on bedrock_usb (USBD) instead of embassy-usb and embassy-stm32's driver: a `const` device,
  the `ww` function, `bedrock_usb::InterruptHandler` in `bind_interrupts!` (shared with UCPD on the G0's
  `USB_UCPD1_2`). Default stays `embassy`; matrix entries for both (`g0usbm`, `g0usbb`). Generator: `bedrock_gen.py` (`--usb-stack`),
  `templates/app/src/ww.rs.j2`; builds, not yet run on hardware (USBD-7, portwright FW-66).
- 🧪 **TPL-84 Stored label in the USB interface string**: with `--settings`, `--wire-weaver` and USB, `start()` in
  `src/ww.rs` appends the label to `server_impl::API_ID` (`wire_weaver::api_id::with_label`), so `ww list` shows it
  without opening the device, on embassy-usb and on bedrock_usb (`Str::Runtime`). A label set later shows after the
  next boot. `templates/app/src/ww.rs.j2`, matrix entries `g0set`, `g0setm`, `g0usbbs`, `h725rb`, `pico`, `report`;
  builds, not yet run on hardware.
- 📋 **TPL-29 embassy main for RP, nRF and ESP**: `--embassy main` dies for them (`cmd_new`); main renamed RP API
  too (`pads::vals::Drive::_8mA`, `embassy_rp::mode::Blocking`, seen porting rePort, usb_io_fw).
- ✅ **TPL-33 Errata note**: `new` prints where the chip's errata sheet is (`errata_note()`: STM32 from stm32-data's
  `errata_sheet` doc plus efton.sk's STM32 gotchas, a pointer for RP / nRF / ESP), also in the generated
  `README.md`; `references/errata.md` lists where per vendor and the errata the template handles; SKILL.md
  workflow step 2 and AGENTS.md *Conventions* say to read it.

- ✅ **DEV-1 Native USB interface** for the Rust API (WireWeaver over USB, TPL-10).
- 🧪 **DEV-2 `fw_info` trait**: `--wire-weaver` firmware serves `ww_firmware_info::FirmwareInfo` (name, version, git
  commit and dirty flag, build time, profile, GNU build id) from `<Root>Consts`; not tried against a host yet.
- 🧪 **DEV-12 Status LED crate** (`bedrock_led`): the breath / blink animation with eased fades (smoothstep, exact
  and monotonic in 32-bit multiplies), gamma 2 and a perceptual peak, an identify blink, u32 math only (no 64-bit
  libcalls on the M0+), host-tested (`Animation`, `ease`, `scale`, `duty`); `Leds<N>`, N LEDs under one indication
  (mode each, visible each, one peak, a colour per RGB LED as per-channel peak, identify over everything; HAL-free,
  host-tested); `Channel` and `Pwm` over embedded-hal 1.0 `SetDutyCycle` (active-low option, `max_duty_cycle` read
  once); feature `embassy`: `Indication<N>` in a `static` (zero-initialised, `.bss`; one critical section per tick
  for all changes) and its `run` loop (10 ms ticker, sleeps while nothing animates); feature `ww-indication`:
  brightness peaks and the identify busy / cap of a `ww_indication::Indication` server. Used by Portwright (two mono
  LEDs, portwright FW-2 / API-9, +32 B flash) and rePort (one, usb_io_fw PLAT-3, +100 B), the same compare values
  as before but for Portwright's old 32-bit ease (at most 6 of 64000 counts). rePort B200 flashed, `device.indication`
  mode, brightness and identify answered (21 Oct 2026, with the interim 64-bit ease, same curve); the RGB path not
  run on a board yet (B135 next). The template does not generate LED code with it yet.
- 🧪 **DEV-13 Shared clock crate** (`bedrock_sync`): the local clock disciplined onto UTC (wire_weaver STD-49 host
  sync, design notes `clock-sync.md`). `SharedClock` (HAL-free, host-tested) follows its best source (a locked line
  beats the host), slews to each new steer point at 1 % instead of stepping (steps only from free or beyond 1 s, with
  a `generation` that changes), coasts in holdover after 3 s without points and counts as free after an hour, with an
  error estimate that grows in holdover; an explicit source list (`Sources`, best first, `set_sources`: a source left
  out is only noted, `None` keeps the fixed ranking; `Source::Line(Line::IrigB | Pps)`); `local_at` for scheduled
  actions. Hot path (`shared`, every LED tick) without
  any libcall on the Cortex-M0+ at opt-level `z` and `3` (checked in the disassembly, 21 Oct 2026): 64-bit adds, 32-bit
  products of chunks up to 32 ms; a gap longer than that takes a cold path with two `__aeabi_lmul`, a steer point
  (once a second) a 64-bit divide. `Oscillator` backend: a chip with a fractional PLL takes the rate in hardware
  (1/64 of each point's rate, unquantised target, clamp without wind-up; tested against a host whose rate lags by its
  30 s window: a PLL 50 ppm slow converges without overshoot); first user B135B PLL1 FRACN,
  not Portwright's HSI trim (too coarse) nor the RP2350 (no fractional PLL). Feature `embassy`: `Sync` in a `static` on
  `Instant` (`shared_now`, `steer`, `wait_until_shared`); feature `ww-timebase`: `ClockServer`, the `Clock` server
  bookkeeping (`steer` reading 32-bit `local`, `sync_status`, `time_map_point`, `configure_sync`, `set_sources` /
  `sources`). States (21 Oct 2026): `Acquiring` while the slew left plus the source's error is above
  `Config::lock_within_us` (2 ms: a full-speed USB board's own error bound is about 1 ms), slewing at 5 %; `Locked`
  once within, slewing at 1 %; back to `Acquiring` beyond twice the setting or on a step; `SyncStatus::slew_us`.
  One steerer at a time (22 Oct 2026, wire_weaver SRV-31): of the host's points, the clock follows one steerer
  (`Steer::steerer`) while its points come within the holdover time, notes others (`Steered::OtherSteerer`), and
  lets the next one take over (slewed) once the followed one was quiet that long; `sync_status` names the followed
  and the last noted steerer (`SyncStatus::steerer` / `noted`, names cut to 24 B). Cost on Portwright (release,
  opt-level 3): flash +1552 B (text +1240, rodata +304, data +8), RAM +144 B; frames at opt-level 3 on thumbv6m:
  `ClockServer::steer` 88 -> 120 B, `SharedClock::steer_with` 104 -> 112 B, `sync_status` 104 -> 176 B. Hardware
  (one of our PCs, 22 Oct 2026): `ww sync` locks the three boards as before (1.2-1.6 s); wire_weaver's
  `two_steerers` example on Portwright and B135: A followed, B noted (answered `Host`, `sync_status` names both) and
  still noted 10 s later, B followed and locked once A stopped (seen by B's host 6.5 s after, its checks come every
  5 s once locked; on the device 3 s quiet plus B's next point).
  Closed-loop test against wire_weaver's `Estimator` (`tests/closed_loop.rs`, simulated USB): a board 250 ms off is
  within 2 ms in 5 s (was 25 s), ticks never above 10.1 ms. Hardware (one of our PCs, 21 Oct 2026, `ww sync` with Portwright B153A, rePort B200 and B135B): all three locked within 2 ms after 1.2 s from a fresh start and 2.4 s after 45 s in holdover; LED phase as ww sync estimates it 30 µs to 1.0 ms apart (±1.5-2.5 ms, rePort's and Portwright's ~1.4-1.8 ms round trips); over 5 min Portwright left once on a -2.0 ms residual (±1.2 ms) and was back in 37 s. No logic analyser on this PC: the phase is not measured on the pins.
- 🧪 **DEV-21 Shared clock on the bus's time** (`bedrock_sync`, feature `bus-time`): `Source::Bus`, after a line and
  before the host, and `bus::BusSync`, a `Sync` as wire_weaver's `BusClock` (CBUS-5), so a board follows its CAN bus's
  time master or is the master. `SharedClock::shared_at` looks back to when a frame started. Missing: a run on boards.
- 🧪 **DEV-14 Status LEDs in phase** (`bedrock_led` with `bedrock_sync`): `Animation::align(SharedTime)` puts a breath
  or blink at `t mod period` of shared time (UTC), WSPR-style, so boards showing the same mode are in phase with
  nothing passed around (wire_weaver STD-50); `Leds::align` for all LEDs, `Indication::run_with(modes, shared, show)`
  reads shared time every tick (`run` unchanged: free-running from the last mode change, as before). Without shared
  time, or for Off / On and periods over 71 min, nothing changes; leaving alignment, the animation runs on free from
  where it was; the identify blink always runs free. Per tick 32-bit math only (one `__aeabi_uidiv` per LED, no 64-bit
  libcall, checked in the disassembly at opt-level `z` and `3`); the cycle start is found with one 64-bit remainder
  only after a mode change or a step of the clock (`generation`). `align` 180 B, `anchor_at` 52 B at `z`. Host
  tests: aligned breath and blink, two devices set at different times agree tick by tick, hand-over to free running,
  a new generation. Hardware check open: Portwright and rePort breathing in phase on one of our PCs.
- 🧪 **DEV-15 Common look** (`bedrock_led::look`): what a status LED shows for what it means, named by meaning and
  the same on every board (`OK`, `BUSY`, `WARN`, `FAULT`, `ALERT`, `HEARTBEAT`, `IDENTIFY`, `OFF`; palette
  `colour::{OK, WARN, FAULT, STORAGE}`; `Look::under` for the `ww_indication` mode); every period divides the 3 s
  `CYCLE_MS`, so on shared time all looks of all boards start together. Used by Portwright (power `OK`, status
  `HEARTBEAT`), rePort (`OK`, was a 4 s breath) and B135 (SD `OK` in `STORAGE` / `FAULT`, CAN `OK` / `WARN` /
  `ALERT`). Kept on a module of `bedrock_led`: it holds `Mode`, the fades and the peaks already; a buzzer or display
  vocabulary would get its own module next to it when one exists. Flashed on all three boards (21 Oct 2026); the looks themselves not yet looked at by a person.
- ✅ **DEV-18 Blink codes** (`bedrock_led::code`): why a firmware won't start, on the status LED, the same on every
  board: one long flash (1 s), then `n` short ones (0.25 s, 0.4 s apart), 1.5 s dark, repeated for about 10 s, red
  on an RGB LED. `blink(code, set_led, delay_ms)` is blocking and HAL-free for the first lines of `main`, before any
  init; then the board reboots into its ROM bootloader. Codes: 1 `UnknownRework` (wire_weaver STD-101, the rework
  guard), 2 `RecordUnreadable`; new reasons take the next number. Host tests of the pattern; the table for people
  is `book/blink_codes.md`. First user: usb_io_fw PLAT-18.
- 🧪 **DEV-16 STM32 ROM bootloader entry crate** (`bedrock_rom_boot`): firmware alone at the start of flash, updated
  by the STM32 ROM bootloader's USB DFU (`ww dfu stm32 flash`); extracted from Portwright (FW-12, FW-45,
  G0B1) and B135 (BOOT-4, BOOT-5, BOOT-9, BOOT-10, H725). `BootWord` in the family's last backup register (G0
  TAMP_BKP4R, H7 RTC_BKP31R; Portwright's format): ROM request, fell-back flag, unhealthy-boot count. `early()` first in
  `main`, before the HAL: resets once when the ROM's leave jumped here (`Entered::from_reset` per family, a second
  jump in a row goes on), takes a request and jumps to system memory (AN2606: G0 0x1FFF_0000, H72x-75x 0x1FF0_9800),
  else counts the boot and returns `Start::Rescue` after three boots without `mark_healthy`; `rescue()`, `reboot()`,
  `after_init()` (the H7's first init resets the backup domain), `usb_serial()` (the ROM's serial form, so a host
  follows the board). Feature `embassy`: `request_reboot` / `reboot_when_asked` (50 ms for the reply),
  `usb_configured` / `healthy_watch`; feature `ww-dfu`: `dfu::{boot_state, confirm, revert, reboot_target, node}`
  (`Profile::InPlace`, always `Confirmed`, last result `Recovery` after a rescue). Raw RM addresses, no HAL
  dependency (checked against stm32-metapac 21). Decisions host-tested; builds and links for thumbv6m (G0B1) and
  thumbv7em (H725) (`just lint`, a scratch firmware calling every function). Not run on a board through this crate
  yet: Portwright and B135 run the code it came from; first user nucleo_g0b1re_template's device suite.
  Not yet: H7A3/7B3 (other RCC offsets, ROM at 0x1FF0_A000), dual-core H745/H755, other families; B135's A/B
  bootloader path (feature `ab`) and its LED codes stay in B135 (`early_with` takes a closure for the code).
- 🚧 **DEV-17 FDCAN channel crate** (`bedrock_can`): an FDCAN (Bosch M_CAN) channel as `ww_can_bus::Can` without a
  HAL, ported from B135's `b135_board::can` (CAN-1) with the kernel clock and the message RAM layout as a
  `Controller` (`h7`: 64 / 32 filters, FIFOs 64 / 32, TX 32 as B135; `h7_half` for a second H7 instance; `g0`: the
  fixed 3 / 3 / 3 RAM and no filter elements, which the `mcan` driver lacks on G0 so far): bit timing from a rate and
  sample point (exact rates only), configuration checks (`resolve`), filters onto elements (`HwFilters::map`),
  frames to send (`tx_plan`, its length a `FrameLen`: exact_units' `OneOf<CanFdLengths>`, an FD payload padded
  up by `fd_len`), error state (`status`), capabilities with the board's terminators, all in `ww_can_bus`'s typed
  numbers (wire_weaver STD-114). Host-tested,
  no_std (clippy for thumbv6m). Used by the template's `--can` (TPL-53, matrix `g0can` / `h7can`) and its host client; B135 could move onto it
  (its firmware keeps `b135_board::can` until its owner decides).
- ✅ **DEV-19 CAN on typed ww_can_bus** (wire_weaver STD-114, wire `w2.0`): `bedrock_can`, the template's `--can`
  firmware (`src/can.rs`, `src/ww/can.rs`) and its suite client (`client/src/can.rs`) on `ww_can_bus`'s typed
  numbers. The arithmetic stays on plain integers and converts at the `ww_can_bus` boundary (`.get()`,
  `Fixed::new`, `Index::new`); `bedrock_can::bit_rate` keeps the plain-integer rate for firmware logs. The CAN code
  of the h7can matrix firmware got 178 B smaller. Matrix `h7can` / `g0can` build against wire_weaver 98913ad only
  once the rest of the template has moved to it (P2528#13nov-0117).
- 🧪 **DEV-20 Strip effects** (`bedrock_led`, feature `strip`, `strip.rs`): rainbow, wave, reactive ripple and colour
  breath for addressable pixels, next to the LED breath and blink (truekeys lights API). Pure no_std functions of a
  `Phase` (shared `UnixMicros<u64>` folded onto a `Period`, one 64-bit remainder per frame), the pixel
  index (`Pixels`, a counted `Pixel` unit; speed `PixelRate`) and parameters; `Period`, `Lifetime` and `Length` cannot be 0, returning a perceptual `Rgb` (u16 per channel); `peak` through `scale` per channel, `Rgb::duty`
  through gamma 2. Host-tested: phase continuity and period, brightness 0 is black, peak respected, the breath matches
  `Animation`. Not on a board yet.
- 📋 **DEV-3 `hw_info` trait**: PCBA name, revision, variant, serial.
- 📋 **DEV-4 `bootloader` trait**: status and entering the bootloader; the built-in ROM bootloader stays reachable
  through the BOOT0 button even when the firmware fails (PCB rule; the button can double as a user button).
- 📋 **DEV-5 Optional traits**: `embedded_log`, `counters`.
- 💡 **DEV-6 Update crate**: one Rust crate for checking and flashing devices, used by a CLI, a GUI and standalone
  (see zsa/zapp).
- 💡 **DEV-7 Web app from the device**: serve a jumpstart app from flash; load the full wasm app from the SD card,
  else the Internet, else a chosen file; version switching and diff loads from the browser cache.
- 💡 **DEV-8 USB and Ethernet devices**: serve the web app and a WebSocket server, give the host an IP from a unique
  10.x.y.z range. Decide whether a TCP server is needed next to WebSockets.
- 💡 **DEV-9 Ethernet discovery**: ZeroConf or similar announce, L2 access fallback (like MikroTik) when the IP is
  unknown.
- 💡 **DEV-10 Python API** forwarding to the Rust API (one source of truth).
- 💡 **DEV-11 Optional WireGuard interface**.

## Build info (`BLD`)

- 🚧 **BLD-1 Build info format** (`bedrock_build_info`): crate, target, compiler and version-control info,
  WireWeaver-serialized with a CRC; owned and borrowed forms. RockFace reads it from the ELF and shows it.
- 🚧 **BLD-2 Embedding** (`bedrock_build`): build-script helper that embeds the compact form and a defmt-interned
  full form (`serialize_build_info`), or the compact form alone for a crate without defmt
  (`serialize_compact_build_info`: the bootloader without its `defmt` feature). Off by default in the template
  (`--build-info`); since BLD-8 it builds with `--bedrock git` too.
- 📋 **BLD-3 Publish the crates** so `--build-info` can be on by default.
- 📋 **BLD-4 Flash SHA / CRC** embedded for quick comparisons, defmt lookup and the bootloader's image check.
- 📋 **BLD-5 Inject build info into the ELF after the build** (no source changes).
- 🚧 **BLD-6 RAM linking option**: `bedrock_build/link_ram_cortex_m.x` exists, not wired into the template.
- ✅ **BLD-8 Builds from git**: the workspace takes WireWeaver by git (root `Cargo.toml`), local work takes the
  sibling `../wire_weaver` through the `[patch]` in `.cargo/config.toml`, which only builds run inside the checkout
  see. So firmware's `bedrock_build` and `cargo install --git ... bedrock_board_cli --locked` work on a PC without
  the sibling; generated firmware with a local `--ww-src` patches every crate of wire_weaver, ww_base and ww_stdlib
  that the build reaches to the local checkouts (one copy of each). Tested matrix entries `g0bi` and `g0bigit`.
- ✅ **BLD-10 WireWeaver pinned by git, no committed sibling patch**: the workspace takes WireWeaver and exact_units
  from git only and Cargo.lock pins the commit, so `--locked` lint and test pass the same on every PC, with no
  `../wire_weaver` next to the checkout or one at any other commit (the committed path patch made
  the lock follow each PC's sibling). Co-development is explicit: `just dev-local` copies
  `.cargo/sibling-patch.toml` to the gitignored `.cargo/dev-local.toml` (included by `.cargo/config.toml`), `just
  dev-git` removes it; bumping is
  `just ww-bump` plus a commit (AGENTS.md *WireWeaver dependency*). Supersedes BLD-8's local patch. WireWeaver's
  layering split moved the crates to `wire_weaver`, `ww_base` and `ww_stdlib`: the workspace takes each from its
  repository, the sibling patch covers all three.

## Robustness (`ROB`)

- 🧪 **ROB-1 flip-link** stack overflow protection (template default, Cortex-M): `linker = "flip-link"` in
  `.cargo/config.toml` (ROB-12). The stack sits below `.data` / `.bss`, checked in the ELFs of the tested matrix;
  a deliberate overflow on a board not yet tried.
- ✅ **ROB-2 Fault handlers** with counters (`DefaultHandler`, `HardFault` with BKP counter).
- 🧪 **ROB-11 Crash capture** (PLAT-7 for every bedrock firmware): `bedrock_crash` keeps a fault / panic record in
  `.uninit` RAM across the reset (magic + CRC, never read after power loss), decodes the reset cause (STM32 `RCC_CSR` /
  `RCC_RSR`, RP `CHIP_RESET` + `WATCHDOG.REASON`) and counts boots; record logic tested on the host. Template: on by
  default on Cortex-M (`--no-crash-capture`), HardFault / panic handlers, `src/last_reset.rs`, served as
  `ww_firmware_info::LastReset` with `--wire-weaver`; builds for the tested matrix. On an RP2350 (B200 rev A,
  usb_io_fw, 3 Nov 2026) a forced panic and HardFault are reported after the reset and symbolized with the ELF, and
  the boot count and `Updated` hold (ROB-14). On an STM32G0B1 (Nucleo, wire_weaver's `examples_mcu/nucleo_g0b1re`, 29 Nov 2026) a forced HardFault and panic are reported after the reset with `RCC_CSR` decoding, and a later reset reads `Software` with the crash kept. Open: the same on an H7 (and its ECC RAM behaviour) and an RP2040;
  nRF `RESETREAS` and RISC-V (`Fault::RiscV`) not done.
- 🧪 **ROB-14 RP crash record wiped as a power loss** (bug, fixed 3 Nov 2026): RP2040 / RP2350 `CHIP_RESET` holds the last
  chip-level reset and its `HAD_*` bits are read-only, while `SYSRESETREQ` resets only the core and the boot ROM's
  reboots don't reach chip level either. So `HAD_POR` from the power-up stayed set, every reset read `PowerOn` and
  `bedrock_crash::boot` discarded the record: crashes, the boot count and `Updated` were lost (B200, usb_io_fw).
  Fix: `bedrock_crash::rp` (marker in `WATCHDOG.SCRATCH1`, which every chip-level reset clears; `CHIP_RESET` read
  only when fresh) and the template's `src/last_reset.rs`; `Updated` rides the same marker through BOOTSEL
  (`UPDATE_PENDING`, written by `src/boot.rs` before `reset_to_usb_boot`), since the ROM erases all SRAM before
  BOOTSEL (RP2350 datasheet 5.2.2). No RP2350 erratum covers it (Appendix D, A2 to A4). Tested on the B200 (RP2350
  A4) with usb_io_fw: panic, HardFault, software reset, BOOTSEL flash and power-on report Panic, Fault, Software, Updated and PowerOn, the boot count holds, crashes decode with the ELF; RP template matrix builds. Open: RP2040 not tried on hardware; the boot
  count restarts at 1 after a BOOTSEL flash (RAM erased).
- 🧪 **ROB-15 Slot store**: `bedrock_slot_store` keeps one document too large for settings (keymap, calibration table,
  image) in two flash slots: header with CRC-32C and sequence number in two to four copies, upload in chunks, one
  sector erase per step, boot scan, mapped reads. Format, recovery, and flash errata: `book/slot_store.md`. Tested on
  fake flash with G0, H7, and RP2350 word and sector sizes, cut at every word. Open: a board with real power cuts,
  several documents per region (the header has a number for them).
- 🧪 **ROB-13 Panic call chain in the crash record**: a panic record keeps up to 32 return addresses found on the
  stack (`bedrock_crash::is_return_address`: Thumb bit, inside `__stext..__etext`, right after a `BL` / `BLX`)
  instead of the raw 32 words above `capture_panic`'s own frame, which never reached the panic site. With
  `-Zlocation-detail=none` (TPL-81) the message has no `file:line`, so the host names the panic site from these
  addresses and the ELF of the record's build id. Heuristic tested on the host; open: a forced panic on a board
  decoded by the host side.
- 🧪 **ROB-21 The call chain of a panic was the one of the crash before** (bug, fixed 27 Dec 2026): `capture_panic`
  copies the RAM record to the stack and searched the stack from below that copy, so it found the 32 stack words of the
  crash before first. Every panic was affected while an older crash was in the record; a HardFault record never, as its
  search starts at the exception frame. The search starts above the copy now (`bedrock_crash/src/call_chain.rs`), and the
  host tests run that same code with the record on the stack. Seen on an STM32G0B1 (Portwright rev A board). Open: two
  different panics in a row on a board with the fix.
- 🧪 **ROB-22 Crash records of firmware with two stacks**: with handlers on the main stack and thread mode on the
  process stack, the search for return addresses ran from the interrupt stack up to `_stack_start`, through memory that
  may not exist. `set_stacks` names both stacks (`bedrock_crash/src/stacks.rs`): a panic and a fault read the stack they
  are on up to its top, and nothing when the stack pointer is outside both. Firmware that does not call it behaves as
  before. Host tests cover the choice of the stack. Open: a panic in a handler and one in thread mode on a board. Return
  addresses in code that runs from RAM are not recognised: `is_return_address` knows `.text` only.
- ✅ **ROB-23 Crash records of a stack overflow**: `capture_fault_at` takes the address of the exception frame and reads
  the frame only when it is whole in one of the stacks of `set_stacks`. Otherwise the message names the stack that
  overflowed and `sp` is the real stack pointer. The handler needs a stack of its own. Host tests cover the
  choice; both stacks were overflowed on an STM32H725 board (B135B, 29 Dec 2026).
- 🧪 **ROB-16 Boot-loop rescue policy**: `bedrock_crash`'s record counts consecutive abnormal resets (panic, fault,
  lockup, watchdog) and, apart, consecutive watchdog resets. `RescuePolicy` says when the firmware goes to the ROM
  bootloader instead of starting: `DEFAULT` is 3 abnormal resets without a healthy mark (`mark_healthy`, after 10 s
  up), or 3 watchdog resets in a row, healthy or not. Any other reset ends both runs; `start_over` clears them before
  the rescue. Record layout v3 (384 bytes). Host tests cover the counting. On truekeys (RP2350 A2) a firmware that
  panics 20 ms or 1.5 s after boot, and one that hangs, reach BOOTSEL after the third abnormal reset, and the record
  survives each watchdog reset.
- 🧪 **ROB-17 Watchdog and feeding rule**: `bedrock_watchdog`: each work loop beats a `Heartbeat` per pass, or marks
  a wait on the outside (a USB host); one feeder task checks the hearts every `Rule::feed_every` and feeds only when
  all are alive, so a hang anywhere resets. `Rule::new` refuses a timeout under 3 feed periods. `rp235x`: the RP2350
  watchdog with its tick generator, started first thing in `main`, paused while a debugger halts the core. Host tests
  cover the rule; on truekeys a hang after init resets after the 2 s timeout and a good image never skips a feed.
- 🧪 **ROB-18 RP2350 boot ROM reboots and rescue**: `bedrock_rom_boot` feature `rp235x` reboots into BOOTSEL through
  the ROM's `reboot()` (`Reboot::Rom`, `rescue()`), with RP2350 errata E19 (FRCE_OFF cleared except PROC1) and E30
  (a delay of at least 1 ms). It writes `Updated` into the watchdog scratch first, re-exports `bedrock_watchdog` and
  shares the embassy reboot task and healthy watch with the STM32 families. Tested on truekeys (RP2350 A2):
  `device.boot.reboot` into BOOTSEL and back with `ww dfu rp flash` reads `Updated`; the rescue enters BOOTSEL.
  Every BOOTSEL reboot carries its `BootselReason` (asked, rescue, key) in the reboot's unused `p1`, which the ROM
  keeps in BOOT_INFO for a host to read over PICOBOOT (read back after a rescue on truekeys (RP2350 A2, over USB, 15 Dec 2026)).
- 🧪 **ROB-19 RP2350 early key read**: `bedrock_rom_boot` feature `rp235x`: `keys_held([MatrixKey; N])` reads keys of
  a diode matrix with plain GPIO first thing after reset, before the clocks: the GPIO banks out of reset, then per key
  its row driven low and its column read 16 times through the pad's pull-up, each after 100 us or more counted in
  TIMER0 ticks of clk_ref (at most 25 MHz), not clk_sys cycles, whose rate the ROM leaves open (two keys took 130 ms on
  truekeys when counted in cycles); `keys_lows` gives the counts for a log. Both pins are left as found, the pads'
  isolation latch (datasheet 9.7) set last, after the row is released. `bootsel_if_key_held` reboots into BOOTSEL
  when one is held. RP2350-E9 (A2 pad leakage) does not apply: "The pad pull-up still works". Host tests cover the
  pad values, the tick bound and the read on a model of the pins and their latches; on truekeys (RP2350 A2) an image
  that reads space inverted reached BOOTSEL over USB with no probe and the good image reads both of its keys free,
  but space held at plug-in read free once (15 Dec 2026), not yet explained.
- ✅ **ROB-20 RP2350 A/B partitions with try before you buy**: `bedrock_rom_boot::tbyb` encodes an A/B partition
  table for slot 0 (`AbLayout::table`, singleton, B linked to A, unpartitioned space open and accepting ABSOLUTE UF2s
  per RP2350-E10), decodes the ROM's BOOT_INFO and gives the trial deadline (`trial_go_on`, 15 s, under the ROM's
  16.7 s). Feature `rp235x`: `boot_info()`, `trial()`, `buy_if_on_trial()` (the ROM's `explicit_buy` from RAM with a
  static 4 KiB scratch, then the cache flush and the XIP setup from boot RAM), and `UntranslatedReads`, a NOR flash
  reading through 0x1C00_0000 so stores outside the partition read right. `dfu::ab_*` answer `BootControl` as
  `Profile::AB(Remap)`. Host tests cover the table words, BOOT_INFO and the deadline; on truekeys (RP2350 A2, over USB, 15 Dec 2026): trial, buy, fallback after a hang and after the deadline.
- ✅ **ROB-12 flip-link was never used**: the template's `build.rs` printed `cargo:rustc-linker=flip-link`, which is
  not a build-script directive (Cargo ignored it), so generated firmware linked with plain rust-lld and `.data` /
  `.bss` sat at the start of RAM. Fixed 15 Oct 2026: `linker = "flip-link"` under `[target.<triple>]` in
  `.cargo/config.toml` (`templates/app/cargo_config.toml.j2`, application and bootloader). The extra-RAM sections in
  `memory.x` lost their tail `. = ALIGN(n)` so an empty one is dropped: flip-link 0.1.12 counts an empty section at
  the end of RAM (RP2350 `.sram8`) as used RAM and left a zero-size stack (fix in knurling-rs/flip-link#142, not
  released as of 19 Oct 2026). Applied to usb_io_fw and portwright.
  The superseded `bedrock_template/` (TPL-20) still has the old line.
- 📋 **ROB-3 HardFault reporting**: blink the address and flags in Morse code, then reboot (default) or keep blinking;
  keep the reason for the next boot.
- 📋 **ROB-4 UsageFault, MemManage, BusFault handlers** with clear messages.
- 📋 **ROB-5 Clock security**: CSS handler; enable LSE CSS; handle backup registers with an explicit backup-domain
  reset or BOR.
- 📋 **ROB-6 Stack usage estimate** (cortex-m-rt `paint-stack`; it caused a BusFault on B200, check before enabling).
- 📋 **ROB-7 Flash EEPROM emulation** with help from the bootloader: a swap page protects the latest config and the
  bootloader state against power loss during erase.
- 📋 **ROB-8 RTT doesn't block forever** when the probe disconnects (detect blocking mode).
- 💡 **ROB-9 Log to backup SRAM or the SD card**; defmt-brtt (RTT plus a ring buffer).
- 💡 **ROB-10 Counter arrays and tracing**: counter arrays, embedded counter names, Hubris-style counters, store time
  differences for tracing.

## Debug tool (`CLI`)

A scriptable command-line tool next to RockFace (the GUI). `bedrock/` has a probe-rs prototype; `bedrock_cli/` and
`fw_registry/` are stubs.

- ⬜ **CLI-1 `bedrock_cli`** and **`fw_registry`** crates: `println!("Hello, world!")` only. The root crate's
  `src/main.rs` is the same.
- 🚧 **CLI-2 Read build info from a connected target** (`bedrock/`, probe-rs).
- 📋 **CLI-3 Build, flash and upload to a local registry** for later defmt decoding by firmware SHA; link and run
  from RAM.
- 📋 **CLI-4 Connect to a running target with defmt**, fetching the ELF from the registry.
- 📋 **CLI-5 Target control**: reset, halt / go, attach GDB.
- 📋 **CLI-6 Diagnostics**: common pitfalls, bootloader state, stack usage, watchdog, RAM / flash ECC, flash CRC,
  flash and RAM usage, voltage and core temperature, HardFault analysis, configuration from flash.
- 📋 **CLI-7 Counters** display and reset.
- 📋 **CLI-8 Memory and registers**: read / write memory, watch an address or variable, registers with SVD decoding,
  where the PC points.
- 📋 **CLI-9 Peripherals**: GPIO status and manipulation, enabled peripherals and their configuration, clock tree
  with PLL frequencies, interrupts (enabled, priority, default handler, in RAM).
- 🧪 **CLI-10 Install the tools**: every generated project has `just setup` (`scripts/setup.py`, TPL-36): rustup with
  the firmware's toolchain and target, probe-rs, flip-link, cnt, ww, espup / espflash as the answers need; root steps
  printed. binutils (`cargo-binutils`, `llvm-tools`) not yet.
- 💡 **CLI-11 Terminal to the firmware**, embassy CPU load, ETM.

## Testing support (`TST`)

- 📋 **TST-1 Host unit tests** in generated firmware (`#![cfg_attr(not(test), no_std)]`).
- 📋 **TST-2 On-target tests** with embedded-test (mcan's HIL crates are an example).
- 💡 **TST-3 Property tests** (`quickcheck`) and embedded-hal mocks.

## Docs (`DOC`)

- 🚧 **DOC-1 Book** (`book/`): common issues (defmt section missing, memory range errors); build info and counters
  pages are empty.
- ✅ **DOC-2 Skill docs**: `SKILL.md`, `references/` (frameworks and tested matrix, memory layout, STM32 notes).

## Board map (`MAP`)

Board infographics for the firmware templates and any dev board: `bedrock_board` (library) and `boardmap`
(`bedrock_board_cli`). The facts come from the board's PCB file (a vendor's Altium or Allegro board through
`kicad-cli pcb import`) and a TOML description (what to draw, what every pin does); the pictures are SVG (PNG on
request, resvg). Example: `firmware_template_skill/scripts/data/boards/nucleo_g0b1re/` (NUCLEO-G0B1RE, MB1360 rev C), the board preset (TPL-45).

- ✅ **MAP-1 Geometry from a `.kicad_pcb`**: `boardmap extract` keeps the footprints of interest (connectors,
  jumpers, solder bridges, LEDs, buttons, chips, crystals) with their pads at absolute positions, nets and side,
  and the outline (`Edge.Cuts` lines, arcs and rectangles, also those an enclosure footprint carries, as on rePort
  B200A), as a small JSON the description points to; the vendor's file is not
  needed afterwards · `bedrock_board/src/geometry.rs`.
- ✅ **MAP-2 Top and bottom views**: the outline, connectors pad by pad with a label each (net name, what the pin
  does, Arduino name, pin number) coloured by role (free, shared, taken, function, power rails), parts of
  interest as labelled boxes, solder bridges with their default state and a few words each; the bottom view is
  mirrored like a board turned over, its labels dodge pads and each other · `views.rs`.
- ✅ **MAP-3 Nets across fitted solder bridges**: a `SB_ON` bridge joins the nets the board file keeps apart, so
  a header pin behind one shows the MCU pin it really carries (CN7-29 is PF0 through SB25) · `nets.rs`.
- ✅ **MAP-4 Power tree**: sources, switches and jumpers, regulators, rails and loads on a grid from the
  description, options off by default dashed · `power.rs`.
- ✅ **MAP-5 Pin table**: every MCU pin with its header positions, what else sits on its net, its role and the
  description's note, plus the solder bridge table (Markdown) · `pins.rs`.
- 📋 **MAP-6 Every template ships its board map**: `docs/board/` with the description, the geometry, the rendered
  pictures and the pin table, `just board` to re-render, the README showing the top view (user, 23 Oct 2026:
  "standard for all templates"). Done for the Nucleo-G0B1RE template; the generator (TPL) should lay the folder
  out for every board it knows.
- 📋 **MAP-7 Label collisions on dense headers**: labels of inside-labelled sockets do not dodge solder bridges
  next to them (CN8 on the Nucleo); a general placement pass would.
- 📋 **MAP-8 Highlight a peripheral**: colour the pins of one function (an SPI, the USB pair) on request, for a
  wiring picture in a docs page.
- ✅ **MAP-9 `boardmap --version` names the git SHA**: version, SHA (`-dirty`) and the commit's time (not the clock) from a small
  `build.rs` (AGENTS.md *Versions*), so an installed build can be identified exactly: `bedrock_board_cli/build.rs`.
- ✅ **MAP-13 `extract --rename` for a vendor's own pin naming**: a whole-string regex rename (`$1` groups,
  repeatable, first match wins) applied to every pad's net and pin right after extraction, before anything else
  sees them. Raspberry Pi's own Pico schematic names its GPIOs `GPIO0`, `GPIO26_ADC0`, ...; the Pico preset's
  `extract --rename '^GPIO(\d+)(_ADC\d)?$=GP$1'` turns them into `GP0`.. (embassy-rp's and `--pins board`'s
  convention) before the board description or the generator ever see them · `Geometry::rename_nets`,
  `bedrock_board_cli`'s `extract` subcommand.
- ✅ **MAP-10 MCU pins named from KiCad's pin functions**: on a board whose nets carry functional labels (`LED`,
  `FDCAN_TX`, B129A CANnify), `extract` keeps each pad's `pinfunction` (`PA11/PA9` → `PA11`) and drops the
  root-sheet `/` of KiCad's net names; the pad's pin name joins its net, so the views colour it by the pin's role
  and the pin table lists `PB14` with its label `LED` (the generator's `--pins board` reads the same); the alias
  column only where a description names any; a `+` in front of a rail (`+VIN_CAN`) keeps its class; the bottom
  view's title drops "(mirrored ...)" when a narrow board has no room for it; `extract --pin-names` renames what a
  symbol calls the pins (`GPIO38_47` → `GP38`, rePort B200A) · `geometry.rs`, `nets.rs`, `pins.rs`.
- ✅ **MAP-11 BGA boards: unconnected balls, shorted pins, horizontal headers**: on the B135B (TFBGA176, TPL-59) a
  pad on KiCad's `unconnected-...` net gets no row in the pin table, only a "Not connected on the board" line, and
  is no free pin for the generator's `--pins board`; two MCU pins on one net (PB3 and PG9) get a row each with the
  other in "also on the net"; pin names with a second function (`PH0-OSC_IN`) count as the pin (`PH0`); net labels
  drop the hierarchical sheet path (`/MCU_H7/PE0` → `PE0`); `labels = "outside"` labels a header lying across the
  board above its top row and below its bottom row, turned on their side · `nets.rs`, `pins.rs`, `views.rs`,
  `bedrock_gen.py` `board_pins()`.

- ✅ **MAP-12 Pin names from symbols that number every pin**: some KiCad symbols name pins `PC13_1` and the G0's
  remap pads `PA9/PA11_33` (B153A Portwright): `extract` drops the `_<pad>` suffix when every pad of a footprint has
  it (not when that would leave a connector's `Pin_1`, `Pin_2` all one name), a remap pad whose first name is
  another pad's takes its other GPIO name (pin 33 is PA11), and views and the pin table show a hierarchical
  sheet's net without its path (`/MCU/IO7_EXT` is `IO7_EXT`) · `geometry.rs`, `nets.rs`.

## Board description (`BOARD`)

One typed `board.toml` per board says which MCU pin does what, for every revision and rework. The schema, its loader
(`sl_board_model`) and its checks (`spl check`, embedded tier `brd-1` to `brd-7`) are spirit_level's; this repo
holds the generator and the firmware side. Format and checks: [book/board-description.md](book/board-description.md).
Release board-0.1 in tpm (P2528): a generated `board.rs` with every revision compiled in, picked at run time.

- ✅ **BOARD-1 Schema and loading**: `[board]`, `gpio` (output with `init`, input with `pull`, analog), `periph`
  (instance and signals as stm32-data names them), `led`, `button`, `reserved`, `short`, `free`; a pin as `"PB9"`
  or `{ pin, net }`; unknown keys refused; every value with its span, structural mistakes reported at their line.
  Revisions (`[rev.X]`) and reworks (`[rework.N]`, `revisions` they apply to) are patches over the base (an entry
  replaced whole, `remove = ["SECTION.NAME"]`, a revision's own `pcb`); configurations: each revision, with each
  rework, with all; two reworks changing one entry refused · spirit_level `crates/sl_board_model/` (moved there from
  `bedrock_board_model`; the git dependency in `Cargo.toml` is where `gen` takes it).
- ✅ **BOARD-3 B135's description**: rev B from the B135B preset and board map, rev A from the B135A KiCad board,
  clean on both PCBs (spirit_level's `sl_lints_board` fixtures). The
  first check found PA0_C and PA1_C (J203-1 / J203-2) named nowhere, in the preset and the board map too; the
  firmware's pins as they are (spirit_level's `b135_fw_today` fixture) show
  vb135_fdcan_iso_usb_fw driving B135A's LEDs on B135B (PD14, PD13, PA10 not connected, PD12 is FDCAN3 RX) ·
  spirit_level `crates/sl_lints_board/tests/projects/b135/boards/b135/board.toml` until BOARD-4 moves it into
  vb135_fdcan_iso_usb_fw.
- 📋 **BOARD-4 `bedrock-board gen` for embassy-stm32**: committed `board.rs` (`Revision`, `Parts`, `split`, early
  init, `[config]`, revision selector, variants), a generic stamp check in `bedrock_build` (shared with RCC-7);
  vb135_fdcan_iso_usb_fw on it.
- 📋 **BOARD-5 RP2350**: GPIO function table, `gen` for embassy-rp, B200A / B200B with `SdPins` and reworks from the
  file (after the B200B boards arrive).
- 📋 **BOARD-6 One board command**: `boardmap` folds into `bedrock-board`, the board map takes pin roles from
  `board.toml`; the template presets on `board.toml` (TPL-83).
- 📋 **BOARD-7 Against `clocks.toml`**: kernel clocks in the plan, USB at 48 MHz, a PWM LED's timer not the time
  driver's (after RCC-2).

## Firmware checks (`LINT`)

Every firmware lesson and checklist item in one catalogue, and a tool that checks what can be checked
automatically, the way better_erc does for schematics. The catalogue ([book/checks.md](book/checks.md)) holds the
checks by category ID (`EXE-1`, `DMA-3`) with severity and where each is checked (`src`, `cfg`, `elf`, `test`,
`review`, `bench`); the items here track the code and the docs around it.

- 🚧 **LINT-1 Check catalogue and checklists**: [book/checks.md](book/checks.md) (177 checks in 22 categories, each
  with its source: the repo and FEATURES id of the bug, or the Notion firmware checklist imported into our
  internal firmware checklist), the [review checklist](book/review-checklist.md) and the
  [bring-up checklist](book/bringup-checklist.md) condensed from it. Detail pages per category are LINT-7 and LINT-8.
- ✅ **LINT-2 Check engine** (crate `bedrock_lint`, CLI `bedrock-lint` in `bedrock_lint_cli`): reads a firmware
  crate into a model (`model/`: its `Cargo.toml` and the workspace root's, the `.cargo/config.toml` files cargo
  reads, `build.rs` and its `cargo:` directives, `memory.x`, `bedrock_fw.json` with the chip, and the source of the
  crate and its path dependencies parsed with syn: tasks, entry points, executors with the vector and the place of
  their `start`, priority calls, spawns, `#[interrupt]` / `#[exception]` handlers, `bind_interrupts!` lines,
  statics with their raw mutex, functions with their calls by name); checks register themselves (`checks/`, one
  file per catalogue id, severity and title from the embedded catalogue); one `Finding` with catalogue id,
  severity (overridable in `bedrock-lint.toml`), confidence (`certain`, `estimate`, `candidate`: never fails),
  spans, fix and fingerprint; checks whose data is missing are reported as not run with the reason; waivers in the
  firmware's files with a required reason (`// bedrock-lint: allow(EXE-3) ...`), unused ones listed; a baseline file
  so only new findings fail; text, JSON and SARIF reports; `explain ID`, `checks list [--all]`, `model` (the model
  as JSON); shell completion of check ids with their titles. Proves itself with STK-1, STK-2, STK-4 and EXE-3,
  each with fixtures under `bedrock_lint/tests/fixtures/`. No `cargo metadata` and no chip tables yet: the
  checks that need resolved features or per-chip data add them (LINT-3, LINT-4). Clean on usb_io_fw, portwright,
  vb135_fdcan_iso_usb_fw and the nucleo_g0b1re and pico templates (3 Nov 2026).
- ✅ **LINT-3 Executor, interrupt and DMA source checks**: EXE, IRQ and the `src` checks of DMA on the LINT-2 model.
  The model's `context` module (`bedrock_lint/src/model/context.rs`) resolves calls by name (a method call on
  `self` to the caller's type, another only when one method has that name), traces each spawner through function
  parameters to its interrupt executor or to thread mode, and marks what runs in interrupt context and what in
  thread mode, with the chain from its task or handler; findings reached only through calls are estimates.
  - ✅ EXE-1, EXE-2, EXE-4, EXE-5, EXE-6, EXE-7, EXE-8, EXE-9, EXE-12, EXE-13 (`bedrock_lint/src/checks/exe_*.rs`),
    a fixture each. On our firmware (3 Nov 2026): portwright's ADC and UART ring readers beside the USB device
    (EXE-1 candidates), usb_io_fw's `safe_off` awaiting I2C in the server (EXE-8) and the `Waker::noop` of
    sd_proto's simulator (EXE-9), and EXE-12 on most WireWeaver handlers (134 in usb_io_fw); no false positive
    left in the rest. EXE-10 is a `cfg` check (LINT-4), EXE-11 an `elf` one (LINT-5).
  - ✅ IRQ-1, IRQ-2, IRQ-4, IRQ-5, IRQ-6, IRQ-8, DMA-2, DMA-4, DMA-6 (`bedrock_lint/src/checks/{irq,dma}_*.rs`),
    a fixture each. On our firmware (3 Nov 2026): IRQ-4 candidates on usb_io_fw's `DMA_IRQ_0` and portwright's
    `DMA1_CHANNEL2_3` (two channels of one DMA driver sharing a vector, by design); IRQ-6 on portwright's `cpu.rs`
    idle-time measurement (disable / wfe / enable, not nested: benign, to waive in portwright, LINT-9);
    IRQ-8 asks for the IRQ number recorded (raw, as FLT-2 asks; their logging is FLT-2's finding). IRQ-1, IRQ-2 and IRQ-5
    give nothing on the three today (no wholesale flag clear, no ISR `modify()`, every unmasked vector has a
    handler or binding); DMA-2 needs an M7 part (none of the three), DMA-4's ring consumers (portwright's UART
    and ADC) already count their overruns, and DMA-6 needs software writes to UCPD_TXDR (portwright's UCPD is
    CC-PHY only) — only their fixtures exercise those three. No false positive left in the rest.
- 🚧 **LINT-4 Configuration checks**: the `cfg` checks (CFG, SIZ profile checks, LOG-2, CLK-2, MEM memory.x checks,
  EXE-10, CNT-3) on the LINT-2 model, no new model fields. Done: CFG-1, CFG-2, CFG-4, CFG-5 (STM32 only), CFG-6,
  CFG-7, SIZ-3, SIZ-4, LOG-2, CLK-2 (cfg half: `time-driver-any` only, the src half is LINT-3), MEM-1, MEM-2, MEM-7,
  MEM-12 (cfg half: the `-Tdefmt.x` directive, the `.defmt` section itself is LINT-5), CNT-3, EXE-10; each with a
  fixture, and sanity-checked against `bedrock_gen.py new` output for STM32G0, RP2040 and an H7 bootloader layout
  (caught a real CFG-6 false positive — critical-section doesn't need to be a direct dependency — and a MEM-7 bug
  that only matched `- ORIGIN(FLASH)`, missing the bootloader layout's `- ORIGIN(BOOTLOADER)`; both fixed before
  landing). Not done, each needs more than the current model: CFG-3 (needs the justfile, not read yet), CFG-8 and
  SIZ-2 (both really ask "was the git-only / dev-profile path ever built", which needs CI knowledge the model
  doesn't have), MEM-8 (needs a per-chip flash erase-page-size table; none exists on the Rust side, and duplicating
  `stm32.toml`'s data is its own effort), MEM-11 ("linker warnings ignored" has no clear automatic form: the one
  known instance, RP235x `_stext` alignment, was already fixed structurally in the template rather than by
  promoting a linker warning to an error).
- ✅ **LINT-5 ELF checks**: the `elf` checks STK-3, STK-5, STK-6, SIZ-1, SIZ-5, SIZ-6, MEM-3, MEM-6, MEM-10, DMA-1,
  PERF-2, PERF-3 and ERR-3 on `--elf` (`checks/`), with the model's ELF (`model/elf.rs`: sections with their load
  address, LOAD segments, demangled symbols; `CallDepths` for the deepest path), the `MEMORY` regions of memory.x
  (`model/memory_x.rs`) and Thumb code read without a disassembler (`model/thumb.rs`: frames from `push` / `sub sp`
  / literal-loaded prologues, calls from `bl` and tail branches; calls through pointers are counted, not followed,
  so STK-6's depth is an estimate). Thresholds in `[limits]` of `bedrock-lint.toml`. Chip tables: G0 / H7 backup
  registers (MEM-6), H7 DTCM (DMA-1), G0B0 / G0B1 / G0C1 bank 2 (ERR-3), the M0 / M0+ families (PERF-2). STK-5,
  PERF-3 and ERR-3 have only their `elf` part so far; their `src` part goes into the same check file (SIZ-5's
  is LINT-11's).
  `bedrock-lint frames <ELF>` lists the largest frames and the deepest path. Fixtures are synthetic ELFs written
  by the test from an `elf.toml`; checked by hand on a generated G0B1 embassy firmware (3 Nov 2026).
- ✅ **LINT-6 Host input, error path, fault handler and pin source checks** (`bedrock_lint/src/checks/`): the `src`
  checks of HOST, CNT, FLT and PIN, on a body walker that enters macro calls and an index of code identifiers
  (`model/scan.rs`). HOST-1 (panics a host value reaches in a WireWeaver handler and the crate-local functions it
  is handed to, followed by name: `unwrap`, indexing, division, overflow, `assert!`, `todo!`), HOST-3 (a host
  value's catch-all mapped to a default), HOST-5 (a refused request not counted), CNT-1 (an error branch without a
  counter), CNT-2 (`&mut` or a u64 pointer on the counter buffers), FLT-1 (HardFault spins or is missing), FLT-2
  (logging, counting or a panic in HardFault / DefaultHandler), FLT-3 (`exc_return!()` not first), FLT-4 (no
  UsageFault / MemManage / BusFault handlers, or not enabled, on M3 and up), FLT-5 (reset cause never read), FLT-7
  (no watchdog, or fed from an interrupt or a loop that checks nothing), FLT-8 (no boot-loop rescue), FLT-9 (USB
  firmware that never calls `usb_configured()`), PIN-1 (a pin driver dropped), PIN-2 (something slow before the
  first output is set up, the source part), PIN-4 (RP FUNCSEL switched at run time), PIN-6 (a stolen pin with a
  second owner), PIN-8 (unused pins left floating on F0/F1/F2/F3/F4/F7/L1), PIN-9 (a pin map chosen by a cargo
  feature), PIN-16 (G0 pin read under the UCPD dead-battery pull-down). Fixtures from portwright FW-19, FW-22,
  FW-48, FW-62, usb_io_fw API-5, IF-2, IF-16, PLAT-7, PLAT-9. Name resolution without types keeps findings in
  callees at estimate or candidate. On usb_io_fw, portwright, b135_fw and the templates the real findings are
  no watchdog anywhere (FLT-7), the template's fault handlers (FLT-2, TPL-78), usb_io_fw's spinning HardFault
  (FLT-1, its PLAT-7) and run-time FUNCSEL switches (PIN-4), one HOST-3 in b135_fw `led::set_mode`, and uncounted
  error branches (CNT-1): LINT-9 works through them (3 Nov 2026). The other `src` checks are LINT-11.
- ✅ **LINT-11 Boot, supply, flash, clock, errata, external chip, USB and log source checks**: the `src` checks
  that LINT-6 doesn't take, one file each in `bedrock_lint/src/checks/` with a fixture under
  `bedrock_lint/tests/fixtures/`: BOOT-1 (ROM jump back not detected), BOOT-2 (H7 supply written blind, H7),
  BOOT-10 (DBP / RTCEN turned off behind the caller), PWR-1 (no BOR level or PVD, STM32), PWR-3 (backup domain
  neither used nor reset, STM32), PWR-4 (RTC source or RCC_BDCR written in a firmware with backup state, embassy
  STM32), FLS-1 (flash driver without `ww_ecc_flash`, or without its G0 NMI hook, ECC parts), FLS-2 (two flash
  owners, `FLASH::steal`), FLS-3 (RP flash write from core 1 or with core 1 started outside `spawn_core1`; DMA reading
  flash not found), FLS-4 (no CRC of the image; the ECC half is the bring-up checklist's), CLK-3 (HSE / LSE without
  CSS, CSS without an NMI handler, STM32), CLK-5 (USB without an exact 48 MHz source, STM32), ERR-2 (erratum poke
  without its number, or not quoted), ERR-4 (FDCAN EFBI or dedicated Tx buffers, G0 / H7), ERR-5 (FDCAN DAR without
  the retransmit, H7), ERR-6 (RP2350-E9 pull-down with the input buffer on), ERR-7 (RP2350-E30 reboot delay 0,
  RP2350-E19 FRCE_OFF bits), ERR-8 (G0 ADC step right after a disable, efton gotcha 221), ERR-11 (RP2350 revision
  from CHIP_ID.REVISION), EXT-4 (external register read-modify-written; clear-on-read not found), EXT-7 (`x - 1`
  field encoding without a range check), EXT-12 (RCC enable not read back, STM32), USB-1 (high-speed bulk max
  packet, bInterval), USB-3 (single-buffered bulk endpoints, G0), LOG-1 (RTT that can block) and SIZ-5's source
  half (`Debug2Format`, a formatting panic handler, `unwrap` on a sure `Result`). Errata quoted from ES0548 /
  ES0491 (`references/errata.md`), the RP2350 datasheet appendix D and efton.sk. Shared helpers in
  `model/scan/words.rs` (every identifier with its place, identifier words, method calls in order, constants).
  The `clean` fixture carries the right code for each (`src/lint11_*.rs`). Run on usb_io_fw, portwright,
  vb135_fdcan_iso_usb_fw, portwright_template and generated g0 / h7app / rp2350 firmware (3 Nov 2026); the findings
  read by hand are real (TPL-69, TPL-79, TPL-80 in the template; portwright's `ww_ecc_flash` without `on_nmi()`
  and its UCPD clock not read back; vb135's HSE without CSS), the one false positive (PWR-3 in an embassy-boot
  bootloader) is fixed with a fixture. Filing them in those repos is LINT-9.
- ✅ **LINT-7 Detail pages, first half**: `book/checks/` pages for EXE, IRQ, DMA, STK, MEM, SIZ, FLT, BOOT, PWR,
  FLS, LOG, CNT (12 pages, 98 checks), each with what it catches, why it matters, a concrete example (mostly from
  the catalogue's own sourced comments), how it's checked and the fix, cross-linked to the other detail pages and
  to `firmware_template_skill/references/` where the generator already documents the mechanism.
- ✅ **LINT-8 Detail pages, second half**: `book/checks/{pin,clk,err,ext,usb,host,cfg,perf,test}.md`, one section per
  check (what goes wrong, why, our example, the fix, how it's detected, references quoted from the document where
  one applies — ES0548, ES0491, the RP2350 datasheet errata, efton.sk gotcha 221), linked from `book/checks.md`'s
  79 lines in these categories with 📖.
- 📋 **LINT-9 Clean on our firmware**: the lint runs on usb_io_fw, portwright, vb135_fdcan_iso_usb_fw and the
  board templates; real bugs filed in those repos' FEATURES.md, false positives fixed in the checks, the rest in a
  baseline.
- ✅ **LINT-12 Code size per source file**: `bedrock-lint code-size <ELF>` (`model/code_size.rs`): code bytes
  per source file from the DWARF line table, so code that LTO inlined across crates still counts where it was
  written; `--by-crate` (registry `name-x.y.z`, git checkouts, `core` / `compiler-builtins`, path crates by their
  directory), `--match` to pick files, `--top`. Only executable sections count. bedrock_usb's `just usb-size`
  uses it; the per-file numbers of the USB baselines (bedrock-usb design, FW-66) are measured this way.
- 📋 **LINT-10 bedrock-lint CLI polish**: record each invocation per subcommand locally (the CLI usage rule), bash
  completion through wire_weaver `ww`'s adapter (`wire_weaver_cli/src/complete.rs`) instead of clap's own, and
  `check` on a virtual workspace runs every firmware member instead of naming them.

## Clock planner (`RCC`)

The clock tree worked out exactly on the host, checked against the reference manual, datasheet and errata, and
committed as `clocks.rs` next to a board's `clocks.toml`; at boot the firmware only writes the precomputed register
words. Every frequency is an exact rational (a PLL with FRACN is ref·(N + FRACN/8192)/(M·P)), every limit names the
document section it comes from, and a FRACN steering range is checked at both ends. First family: RM0468
(STM32H723/733, H725/735, H730), first board: B135 rev B. Design notes live in our internal project folder
(`design/h7-clock-plan.md`).

- 🧪 **RCC-1 H72x clock model and checks** (crate `bedrock_clocks`): every clock, limit and target an exact_units
  `Exact<Hertz>` (VDD `Exact<Volt>`, targets with a `Tolerance`, steer ends `Ppm<i32>`), the dividers bounded
  types (`Divm`, `Divn`, `Divpqr`, `Fracn` with the RM field range as their `Range`, refused in exact_units' `OutOfRange` words; HSIDIV, HPRE, PPRE enums whose
  constructors refuse what the register can't hold, with the RM section), `h72x::config` (part number decoding, supply, VOS, HSE / HSI / CSI / HSI48 / LSE, three PLLs
  with FRACN and a steer range in ppm, bus prescalers, TIMPRE, 15 kernel muxes, peripherals in use, targets, named
  allowances), `h72x::tree` (every clock exactly), `h72x::limits` (each limit with its RM0468 Rev 3 / DS13311 Rev 3 /
  ES0491 Rev 9 / AN5337 Rev 4 location), `h72x::check` (all findings at once with the config key, the exact value,
  the range and the source: PLL ref / VCO / outputs per VOS, PLL1 DIVP even, medium-VCO FRACN refused, steer ends outside FRACN, buses per VOS, timer clocks,
  kernel clocks per Table 56, 50 % duty for SDMMC / ADC, USB exactly 48 MHz and AHB above 30 MHz, the H725 VFQFPN
  without LDO, VOS0 VDD minimum, boost refused unless allowed by name, VOS0 lifetime warning, ES0491 2.16.1 /
  2.18.1 / 2.18.4). Tested on the host with B135's tree (`bedrock_clocks/tests/b135.rs`: VOS1, 398 MHz exact with
  FRACN mid-range) and at every voltage scale (`tests/vos.rs`: a valid tree at each of VOS0..VOS3, a refusal one
  FRACN step over each CPU / AXI / APB / PLL output / FDCAN kernel limit, the flash wait-state band edges, VOS0 and
  the boost behind their allows, every PLL and sys_ck source, integer and fractional, wide and medium VCO). Open: the H723 / H730 /
  H733 / H735 datasheets (supply per package), MCO1/2 (set right after reset, before the oscillators: RM §8.7.6), LSE / LSI and the RTC domain, HSI / CSI tolerance.
- 🧪 **RCC-3 Register encoding and clocks.rs**: `h72x::regs` (PWR_CR3, PWR_D3CR VOS, FLASH_ACR computed from Table 16,
  RCC_CR, PLLCKSELR, PLLCFGR, PLLxDIVR, PLLxFRACR, CFGR, D1/D2/D3CFGR, the four kernel mux registers, as
  stm32-metapac register types set through the PAC's setters, which are not `const`, so on the host) and `h72x::emit` (`clocks.rs` with a `@generated` header carrying the source path
  and its FNV-1a hash, one const per register with its fields in the comment, exact frequencies as exact_units
  `Fixed<Hertz, Rational<1, D>, u64>` plus a named `_HZ_FLOOR`, FRACN ranges with Hz per step, the `PLAN` for
  `bedrock_clocks_rt`). Golden file `bedrock_clocks/tests/golden/b135b_clocks.rs`.
- 📋 **RCC-2 clocks.toml and the bedrock-clocks CLI**: TOML front end with spans so a finding points at a file line
  and key; `bedrock-clocks check | gen | explain`.
- 🧪 **RCC-4 Runtime apply and verify** (crate `bedrock_clocks_rt`, no_std, no PAC): `h72x::apply(&Plan)` in the
  RM0468 order (supply, VOS with VOSRDY and for VOS0 ACTVOS, HSEBYP before HSEON, PLLs in the Figure 48 order,
  FLASH_ACR and prescalers read back before the switch, SWS, kernel muxes last, HSI off when unused), every wait
  bounded and named in `Error::Timeout(Step)`; PWR_CR3 written once and read back, `Error::SupplyLocked` when an
  earlier writer since power-on left another value; back to HSI first when a PLL already runs; HSEBYP set to the
  plan's (HSE off first) when an earlier firmware left the other one, since it survives a system reset (RCC-10). `verify(&Plan)`
  names the first register that differs; `set_fracn` steps a running PLL within the planned range, reading each
  write back and holding PLLxFRACEN low for 2 ref_ck periods (`FracnRange::latch_hold_reads`, emitted by the
  planner): back to back, B135 missed the latch 6/40 (PLL1) and 11/40 (PLL2) times; no document gives the hold, it
  is measured (book CLK-10). Host tests on a simulated chip with B135's golden `clocks.rs`
  (`bedrock_clocks_rt/tests/apply.rs`); addresses and bits held to stm32-metapac. Hardware: RCC-10 (readback
  matches the plan, FRACN steps exact within ±72 ppb, apply + verify +1620 B .text against embassy's +5620 B).
- 📋 **RCC-5 FRACN steering** in `bedrock_clocks_rt` as a `bedrock_sync::Oscillator`, from the plan's FRACN range.
- 📋 **RCC-6 Derived settings with named tolerances**: USART / LPUART BRR, FDCAN bit timing, SDMMC CLKDIV, timer
  tick, I2C timing, each with its achieved value and signed error.
- 📋 **RCC-7 clocks.rs kept in step**: `bedrock_build` stamp check of the TOML hash in a firmware's build.rs, and a
  bedrock-lint check that reruns the planner.
- 📋 **RCC-8 Embassy path**: an emitted embassy `rcc::Config` checked by `verify` after `embassy_stm32::init`; a fork
  branch with `init_with_clocks` (embassy can't start on clocks already set).
- 📋 **RCC-9 Flash and boot time measured** against embassy's RCC init for the same tree. Baseline: embassy's init
  adds 5620 B of `.text` on thumbv7em at opt-level "z", fat LTO (internal design note).
- ✅ **RCC-10 B135 rev B on hardware** (bare firmware `vb135_fdcan_iso_usb_fw/dev/b135b_clocks_hwtest`, silicon rev Z,
  REV_ID 0x1001): `apply` Ok and `verify` Ok on all 24 boots, all 21 RCC / PWR / FLASH registers equal the plan words.
  Reset paths: debugger and watchdog reset take the already-set supply path (no `SupplyLocked`), a power-on the write
  path (PWR_CR3 0x46 → 0x44), and a start after the ROM bootloader's jump works too. A fresh-boot `apply` takes about
  208 µs, 69 µs of it the PLL lock. sys_ck at seven FRACN points is within ±72 ppb of the plan against HSE, PLL2 within
  ±205 ppb. `.text` of apply + verify: +1620 B (embassy +5620 B). MCO1 (pll1_q ÷ 10 on PA8, set before the oscillators
  as RM0468 §8.7.6 asks) on a Saleae Logic 8 at 100 MS/s: 9 950 041.4 Hz over a 3 s gate (29 850 123 periods), +4.2 ppm
  against 9.95 MHz, inside the Logic 8's ±50 ppm timebase (Saleae "Time Measurement Error") and the HSE's own tolerance.
  FRACN1 steps in one capture against the same timebase: +1 step 12.29 Hz (plan 12.207), +10 122.18 Hz (plan 122.07),
  +81 988.99 Hz (plan 988.77), with 0.4 Hz drift of the nominal over the 8 s capture as the error bar. USB HS / FDCAN /
  SDMMC, and USB after the ROM's leave (USBSEL left on HSI48 with HSI48 off), belong to RCC-8. Results: our
  internal design/h7-clock-plan.md "Hardware test".
- ✅ **RCC-13 `set_fracn` latch could miss** (found on B135 rev B by RCC-10, fixed by 990395d): FRACEN cleared, FRACR
  written and FRACEN set back to back sometimes left the PLL on the old FRACN while FRACR read back the new one (back to
  back: PLL1 35/40 and 29/40, PLL2 27/40 and 29/40 steps latched). `set_fracn` now reads back each write and holds
  FRACEN low for `FracnRange::latch_hold_reads` (2 ref_ck periods): 240/240 for both PLLs on B135. Check catalogue
  CLK-10; vb135 PLAT-10 has the same pattern.
- 🧪 **RCC-14 G0B1 / G0C1 clock model, checks and clocks.rs** (`bedrock_clocks::g0`, RM0444 Rev 5 / DS13560 Rev 6 /
  ES0548 Rev 4, each limit with its section): part decoding with flash size (dual-bank), Range 1 / 2, HSE crystal or
  bypass, HSI16 ÷ HSIDIV, HSI48 with the CRS on the USB SOF (RELOAD and FELIM from RM §6.4.3-6.4.4), the PLL (bounded
  knob types `Pllm` 1..=8, `Plln` 8..=86, `Pllp` 2..=32, `Pllqr` 2..=8), SYSCLK / HCLK / PCLK / TIMPCLK, all RCC_CCIPR
  / CCIPR2 muxes but CEC. Checks: PLL input 2.66..16 MHz, VCO 96..344 / 128 MHz (DS Table 47 over the RM's 64 MHz),
  P / Q / R per range, SYSCLK 64 / 16 MHz, HCLK / PCLK 64 MHz, flash wait states (Table 12), HSE and HSI48 per range,
  ADC kernel 122 MHz and fADC 35 / 16 MHz, USB exactly 48 MHz with PCLK ≥ 12 MHz (§37.5.2) and the CRS on HSI48, UCPD on
  HSI16, prefetch on a dual-bank part refused (ES0548 2.2.10, `allow.prefetch_dual_bank`), HSIDIV ≠ ÷1 warned (ES0548
  2.2.4). Register words from field positions written out (`g0::regs::field`), held to stm32-metapac's G0B1CE in their
  own pass (`tests/g0_metapac.rs`, feature `metapac-check-g0`); metapac's CRS TRIM is 6 bits where RM0444 Table 37
  says 7. Golden test with Portwright's tree (`tests/portwright.rs`: HSI16 × 8 ÷ 2 = 64 MHz, ADC 32 MHz, USB on HSI48 + CRS).
  🧪 until a board runs it (B153A).
- 🧪 **RCC-15 G0 apply and verify** (`bedrock_clocks_rt::g0`): RM0444 order (back to HSISYS with the PLL off, Range 1
  before raising clocks and Range 2 after lowering them with VOSF, HSEBYP only with HSE off, PLL configured while off,
  wait states up before the switch and down after it, muxes, the CRS with CRS_CFGR before CEN, HSI16 off when unused),
  bounded waits named in `Error::Timeout(Step)`, `verify` naming the first register. Host tests on a simulated chip
  with Portwright's golden plan (`bedrock_clocks_rt/tests/g0_apply.rs`). Not on hardware yet.
- ✅ **RCC-16 G0 flash measured on Portwright**: no saving on the G0. Portwright (portwright 65408a6, embassy fork
  9cdf640, nightly-2026-11-02, fat LTO) built with embassy's RCC init against `g0::apply` on the golden plan, with
  embassy-stm32 patched for the measurement (a `rcc-external` feature: no RCC writes, only the LSI / RTC setup and the
  frequency table filled from the plan's consts, the shape RCC-8 needs). `.text` in bytes (`.data` 844 / 848 and
  `.bss` 60208 / 60184 unchanged):

  | variant | opt-level z | opt-level 3 |
  |---|---|---|
  | embassy RCC init | 249680 | 372056 |
  | `apply` only | 249800 (+120) | 372476 (+420) |
  | `apply` + `verify_checks` on a `static` table | 250220 (+540) | 373292 (+1236) |
  | `apply` + `verify` | 250396 (+716) | 373116 (+1060) |

  With a constant `Config`, LTO folds embassy's G0 init to a few hundred bytes (`bedrock-lint code-size --by-crate`
  at z: embassy-stm32 −202, stm32-metapac −102, core −172, bedrock_clocks_rt +878), unlike the H7 init's 5620 B
  (RCC-9). `verify` is most of the cost: its read-back table with register names. On the G0 the plan buys
  build-time checks, reviewable register words and the errata in one place, not flash. Embassy still needs its
  frequency table (drivers, the TIM4 time driver) and its LSI / RTC setup (RCC-17).
- 📋 **RCC-17 LSI, LSE and the RTC clock in the G0 plan**: Portwright's backup domain (TAMP boot word, `bkp_cnt!`, the
  rev A hub hold in RTC_CR) survives a reset only while RCC_BDCR keeps the same RTCSEL; embassy's `LsConfig` sets it
  today, so a plan without it still needs that part of embassy's init.
- 💡 **RCC-11 Solver**: targets in, dividers out, written back into clocks.toml.
- 📋 **RCC-12 Template**: H7 board presets carry clocks.toml and the generated clocks.rs.

## USB device stack (`USBD`)

bedrock_usb: a USB full-speed device stack for STM32 with the device fixed at compile time, replacing embassy-usb
plus embassy-stm32's `usb` driver where a firmware wants it. Descriptors are `const fn` output in flash, endpoints
and their buffering are types, classes dispatch statically; the boundary with embassy is stm32-metapac registers
plus the `Peri<USB>`, interrupt binding and RCC enable it hands out. First IP: usb_v4 with 32-bit USB SRAM (G0B1),
first firmware: Portwright (FW-66), baseline ~11.0 KiB of USB code at opt-level z there. Design and the
hardware rules it relies on (RM0444, ES0548, USB 2.0, each quoted) live in our internal project folder
(`design/bedrock-usb.md`).

- ✅ **USBD-1 Crate and const descriptors**: `bedrock_usb` (no_std, no runtime dependencies). Shared types in
  `lib.rs`: `EndpointAddress` / `Direction`, `EndpointKind` (bulk, interrupt; no iso), `Buffering` and the
  zero-sized `buffer::Single` / `buffer::Double`, `Setup`, request and descriptor codes, the `Descriptors` trait.
  `desc.rs`: `Device` / `Function` / `Interface` / `Item` / `Endpoint` as a `const` value and a `len` + `[u8; N]`
  `const fn` pair per descriptor (device, configuration with IADs, alternate settings, endpoints, class blobs,
  strings, string 0, BOS with the USB 2.0 extension, WebUSB and MS OS 2.0 platform capabilities, MS OS 2.0 set with
  function subsets); `Str::Runtime` reserves an index for a string the firmware serves; `Device::check` panics in
  const evaluation on what the descriptors can't express. `layout.rs`: usb_v4 endpoint registers and USB SRAM
  (register n for endpoint n, buffer table, word-aligned packet buffers, both initial descriptor words), checked
  against RM0444 Rev 6 (8 registers, 2048 B, a double-buffered endpoint alone in its register, one UTYPE per
  register, OUT buffer = max packet and encodable in BLSIZE / NUM_BLOCK). `descriptors!` names the arrays and the
  layout, `has(dir, ep, buffering)` works in `const { assert!() }`, a bad device fails the build (compile-fail
  doctests). Host tests per descriptor kind against hand-checked bytes; golden test `tests/portwright.rs`: Portwright's
  set (IAD composite, WireWeaver with 0x40-0x42, CMSIS-DAP v2, MS OS 2.0 at device and function level) equals
  embassy-usb 0.6's `Builder` output, read back through a dummy driver's control pipe; the differences (runtime
  strings, no device qualifier, double buffering in the descriptor) listed there.
- ✅ **USBD-2 EP0 control machine**: `control.rs`, `Control<D, N>` without registers. Events in (`setup`,
  `in_complete`, `out_data`, `reset`), an `Action` out: what to arm on EP0 (`Ep0`: send, receive status, receive,
  send status, stall, idle) and what to change first (`Effect`: set address after the status stage, configure,
  set interface, halt with DATA0). Standard requests from the `Descriptors` tables (descriptors with wLength and
  ZLP by USB 2.0 §5.5.3, address, configuration, alternate settings, GET_STATUS, remote wakeup, ENDPOINT_HALT;
  device qualifier stalled), the MS OS 2.0 set by its vendor code and wIndex 7, WebUSB GET_URL through
  `Handler::webusb_url`; class, vendor and unserved interface requests to a `Handler` tuple (static dispatch,
  `Static` / buffer `Data` / `Reject` / `Unhandled`), runtime strings through `Handler::string`. Descriptors are
  written packet by packet from flash (`packet`), strings encoded on the fly. Host tests `tests/chapter9.rs`: a
  simulated host runs whole transfers and checks each `last` against its own end-of-stage rule (wLength around
  multiples of 64 and of an 8-byte EP0, SET_ADDRESS after the status stage, SET_CONFIGURATION 0 / 1 / 2,
  SET_INTERFACE, GET_STATUS, halt and toggle reset, SETUP during a data stage, MS OS 2.0, strings, class requests,
  bus reset, a Linux-like enumeration). Flash about 2.9 KiB at opt-level z, fat LTO, thumbv6m, for a Portwright-like
  device; RAM 104 B with the default 64-byte class buffer.
- 🧪 **USBD-3 usb_v4 register layer and endpoints**: `bedrock_usb::v4`. `regs.rs`: offsets and bits (RM0444 Rev 6
  §37.6-37.7) and the `Regs` trait, `Mmio` on the chip (no PAC dependency; `tests/v4_metapac.rs` holds every offset
  and bit to stm32-metapac 21's `usb_v4` / `usbram_32_2048`). `chep.rs`: CHEPnR values from the value read, 1 in
  every `rc_w0` bit, toggles as current XOR target. `driver.rs`: start-up (PDWN, tSTARTUP, USBRST, ISTR), the
  interrupt handler (bus reset with EP0, buffer table and address in the handler; CTR clears VTRX / VTTX with
  invariant writes and wakes; the status OUT of a control read re-arms EP0 there; SUSP / WKUP / ESOF), enable and
  halt with DATA0 and retry loops, the device address. `ep0.rs`: the control endpoint's register side for USBD-2
  (`setup`, `data_in` / `data_out` with the other direction STALL or NAK, `status_out` with STATUS_OUT,
  `status_in`, `stall`, `idle`; a SETUP or a bus reset ends a transfer). `endpoint.rs`: `BulkOut` / `BulkIn` for
  `Single` and `Double` and `InterruptIn`, checked against the descriptors at compile time, word copies of USB
  SRAM, the ES0548 2.16.1 800 ns wait before every OUT read (check USB-5). Double buffering hands one buffer at a
  time to the peripheral and the second from the handler (embassy-rs/embassy#7275), SW_BUF and STAT never in one
  write. `state!` sizes the shared `State` by the layout; feature `embassy-stm32`: `InterruptHandler<USB>` as a
  typelevel `Handler` (shares `USB_UCPD1_2` with UCPD) and `embassy::new`; `on_interrupt()` for bare firmware.
  Host tests per rule on the simulated peripheral `sim.rs` (feature `sim` for crates built on it): R1-R9 and R12, R2
  also in `chep.rs`'s own tests.
  Builds for thumbv6m with and without `embassy-stm32`. Not run on hardware yet (USBD-7); flash and stack
  measured with USBD-4's example, where the waits lost their 64-bit division (`regs::cycles`, 1.2 KiB less on the
  M0+).
- 🧪 **USBD-4 Device run loop and G0 example**: `device.rs`, `Usb<D, R, H, N>` over the v4 `Driver` and the
  `Control` machine. `run()` (a loop of `step()`): bus reset (control machine and handlers back to default),
  suspend / resume (`Handler::suspended`, SUSPEN decides when both came), then a whole control transfer per SETUP
  with the `Effect` applied before EP0 is armed (address, endpoints by `Control::is_active` with DATA0, halts); a
  SETUP or a bus reset ends a transfer. Bus status in the shared `State` (`v4::Status`: configured, suspended,
  was configured, resets, resets while configured; `State::status`, `status_changed`). Host tests
  `device/tests.rs` on the simulated chip: enumeration, runtime serial, reset after configured,
  deconfigure, SET_INTERFACE, halt, unknown request, class OUT data stage, a SETUP instead of the status stage,
  suspend, loopback through double-buffered bulk endpoints (R4, R6 clean). Example firmware
  `bedrock_usb/examples/g0b1_loopback` (standalone crate, own Cargo.lock; embassy, STM32G0B1RE, SYSCLK 64 MHz,
  USB from HSI48 with CRS): vendor bulk loopback on EP1 OUT / EP2 IN, both double-buffered, WinUSB through MS OS
  2.0, serial from the UID, a task watching the bus status. `just lint` builds it at opt-level z and 3,
  `just usb-size` measures it (`bedrock-lint code-size`, LINT-12). 8 Nov 2026, thumbv6m, fat LTO: `.text` 20.8 KiB
  at z / 26.3 KiB at 3 for the whole image; bedrock_usb's own code 7.6 KiB at z (control 1996 B, v4 driver 1564,
  ep0 1172, endpoint 806, device 798, desc 428, state 426, chep 318) and 8.0 KiB at 3. Against the 8 Nov baseline
  (Portwright's stack 11.0 KiB at z, 12.5 at 3, with a second interface and the WireWeaver class) the comparable
  number comes from FW-66. Stack at z: the USB task's poll 184 B frame (504 B deepest), the interrupt handler 136 B
  (408 B). Not run on hardware yet (USBD-7).
- ✅ **USBD-5 WireWeaver class** (feature `ww`, `bedrock_usb/src/ww.rs`): `ww_function!` writes the function fragment as wire_weaver_usb_embassy does, with the constants from `ww_link` (TR-23): vendor class, framing as protocol (`UsbFraming` or `UsbSeqFraming`), API id as interface string, bulk OUT and IN, descriptors 0x40-0x42, WinUSB and the GUID at device and function level (`MS_OS_20`, `MS_OS_FEATURES`). `ww::Sender` / `ww::Receiver` are `ww_device::PacketSink` / `PacketSource` on `BulkIn` / `BulkOut`, single or double buffered, the sender with a write timeout (`ww::Sleep`, `embassy-time` feature). Parity: `tests/portwright.rs` `ww_macro` against the embassy-usb golden; host tests in `ww/tests.rs` on the simulated peripheral. Descriptor 0x40 says `bdus` and this crate's version, not `wwue`. Blocked on landing: `Cargo.lock` takes ww_device / ww_link once TR-23 is on wire_weaver's main.
- 🧪 **USBD-6 `bedrock-usb-ch9` host tool** (`bedrock_usb_ch9/`): nusb-based chapter 9 checks against any USB
  device, independent of `bedrock_usb` (talks only standard requests). `list` / `info` enumerate and dump
  descriptors; `run` checks GET_DESCRIPTOR at a spread of wLength around the device and configuration
  descriptors' actual length (R13), SET_FEATURE / CLEAR_FEATURE(ENDPOINT_HALT) and the resulting STALL on every
  bulk endpoint (R12), SET_CONFIGURATION / SET_INTERFACE loops ending on an undefined value that must STALL, and
  a bus-reset loop that re-enumerates and re-opens the device each time; SET_ADDRESS (R14) and the data toggle
  itself (R12) aren't host-observable, so they're exercised only indirectly (noted in `checks.rs`). Host-tested
  (wLength candidate generation, device-selector matching, report counting) and run by hand against a USB2.0
  hub and a HID keyboard on this PC (`info`, `run --only wlength,halt`); not yet run against a bulk-endpoint
  firmware (today's embassy Portwright or a `bedrock_usb` one) — no B153A, Nucleo-G0B1RE or J-Link on this session's
  PC (USBD-7 does that). Linux and macOS only: control transfers go through `nusb::Device` directly, which nusb
  doesn't support on Windows (would need `claim_interface(0)`, a possible follow-up, not done).
- 📋 **USBD-7 G0 hardware test** (nothing waits on it): USBD-4's example on B153A or a Nucleo-G0B1RE: enumeration on Linux and Windows,
  `bedrock-usb-ch9`, loopback rates, the double-buffer STAT behaviour at a conflict read from CHEPnR (RM0444 §37.5.3
  against embassy's driver comment), the CTR-to-read delay measured. Also which descriptor word a double-buffered
  OUT endpoint receives into at DTOG 0: RM0444 Table 228 names `CHEP_RXTXBD` for the reception row, embassy-stm32
  (on Portwright's silicon) and USBD-3 use `CHEP_TXRXBD`, as for transmission.
- 🧪 **USBD-8 OTG backend**: `bedrock_usb::otg`, the Synopsys OTG core in device mode, slave mode without DMA,
  under the same `desc`, control machine and run loop: `Usb::run()` is generic over a `Backend` trait (`device.rs`,
  with `ADDRESS_BEFORE_STATUS`: the OTG core wants DCFG.DAD before SET_ADDRESS's status stage) and EP0 over
  `ControlEndpoint`. High-speed descriptors: `Device::high_speed`, 512-byte bulk and the 2^(n-1) microframe
  interrupt interval at high speed, `CONFIG_DESC_HS`, `DEVICE_QUALIFIER`, OTHER_SPEED_CONFIGURATION, the
  configuration by the enumerated speed (`Control::set_speed`). `otg/regs.rs` (RM0468 Rev 3 §62.14, held to
  embassy-usb-synopsys-otg's `otg_v1` by `tests/otg_regs.rs`), `otg/layout.rs` (receive FIFO by §62.11.3 plus
  embassy's 30 words, a transmit FIFO per IN endpoint sized for its packets at the top speed, RAM OUT buffers;
  `Core::H7_OTG_HS` checked at compile time), `otg/driver.rs` (init in ST's order, bus reset and enumeration in the
  ISR, the receive FIFO emptied into the OUT buffers there, IN stop by §62.15.6 with SNAK / EPDIS, OUT disable under
  the global OUT NAK with the receive FIFO popped in place, halts with DATA0), `otg/ep0.rs`, typed `BulkOut` /
  `BulkIn` / `InterruptIn` (one packet per transfer; `Double` is two OUT buffers, a two-packet IN FIFO),
  `descriptors!(Desc = DEVICE, otg = Core::H7_OTG_HS)` and `otg_state!`. Host tests on the simulated core
  (`otg/sim.rs`, feature `sim`, which lists rule violations) in `otg/tests.rs`, at full and high speed: enumeration,
  qualifier and other-speed configuration, FIFO registers after a reset, loopback, double-buffered OUT, halt and
  toggle reset, deconfigure, SET_INTERFACE, a reset mid-transfer, a stale EP0 IN after a new SETUP, suspend,
  interrupt IN. Feature `embassy-stm32-otg` (`otg/embassy.rs`): `new_ulpi` / `new_fs` on `Peri<USB_OTG_HS>` with
  the pins, VDD33USB (PWR_CR3), the ULPI clock and the AHB ≥ 30 MHz check. Example `bedrock_usb/examples/h725_loopback`
  (STM32H725IG, ULPI, high-speed bulk loopback), built by `just lint`, measured by `just usb-size`: 8 Nov 2026,
  thumbv7em, fat LTO, bedrock_usb's code 8968 B at z (control 2204, otg/driver 2108, otg/ep0 1346) and 11096 B at
  3, the image 22.0 KiB / 33.6 KiB; the OTG_HS handler's frame 104 B (520 B deepest). Not run on hardware yet
  (USBD-13); one packet per transfer limits high-speed throughput (USBD-14).
- 🧪 **USBD-9 usb_v3 port**: `bedrock_usb::v3`, L4, G4, WB (`usb_v3` with `usbram_16x2_1024`), the usb_v4 driver,
  endpoints, `Usb` and layout unchanged. `v3::Mmio` is the `Regs` for it: each 32-bit SRAM word as two half-word
  accesses, low first (RM0440 Rev 9 §45.6.2, "Word (32-bit) accesses are not allowed"), register writes cut to the
  low 16 bits (usb_v4's host-mode `rc_w0` bits are reserved there), `USB_BTABLE` set to 0. The buffer table is
  usb_v4's byte for byte, so `Layout`'s descriptor words hold. `Regs::SRAM_SIZE`: `Driver::new` fails the build
  when the buffers need more than the peripheral has (1024 B here; seven double-buffered 64-byte endpoints don't
  fit, compile-fail doctest). Addresses for G4, L4, WB (`Mmio::of(Family)`), `Family::validate_vddusb` for PWR_CR2
  USV on L4 / WB. `v3::embassy::new`: VDDUSB, RCC, DP / DM on AF10 where the chip has it (L4, WB; the G4's are an
  additional function and stay analog), `USB_LP` (G4, WB) or `USB` (L4); `USB_HP` stays off, since with CTRM set
  every transfer also raises the generic request. Errata read: ES0387 Rev 11 §2.22.4 (L45x) is the G0B1's
  "Buffer description table update completes after CTR interrupt triggers", so the 800 ns OUT wait stays on all
  usb_v3 parts (ES0430, ES0431, ES0456, ES0394 don't list it); the 10 MHz APB minimum is the firmware's clocks; the
  CRC16 one is harmless (COUNT bytes read, OUT buffer = max packet); the ESOF-after-resume one matters only once
  remote wake-up exists (mask SUSPM for 3 ms then); WB's endpoint 0xF one can't happen (endpoints 0 to 7). Not
  checked: the L43x / L44x errata sheet, which the library doesn't have, and tSTARTUP, which DS12288 Rev 6 doesn't
  list (the driver keeps the G0's 1 µs). Tests: `v3/tests.rs` drives `Mmio` and the driver's start-up on memory
  laid out like the chip, `tests/v3_metapac.rs` holds offsets and bits to stm32-metapac's G474.
  `examples/g474_loopback` (170 MHz, HSI48 with CRS) is built by `just lint` at z and 3: bedrock_usb 8274 B at z,
  8962 B at 3; deepest stack from Reset 256 B, `USB_LP` 344 B. The glue builds for G474, L432 and WB55. SOF timestamps (USBD-10) come with the shared
  driver (`Regs::fnr`, `v3::Sof`); the one-shot `Registration` is generic, so `v3::on_interrupt` reads it in place too. Not run
  on hardware yet (USBD-12).
- 🧪 **USBD-10 SOF hook**: SOF frame number and timestamp from the ISR for bedrock_sync (µs clock sync over USB).
  `bedrock_usb`: `State::with_sof(now_us)` / `state!(..., sof = now_us)` is the switch (off by default, 1000
  interrupts a second); `v4/driver.rs` `interrupt()` reads the clock on SOF before any other work and keeps
  `v4::Sof` (FNR frame number, local µs, count, missed = ESOFs while FNR LCK, LCK) in `BusState`; ESOF masked while
  suspended. RM0444 Rev 6 §37.6.2 / §37.6.3 quoted at `regs::fnr` and `state::Sof`; ES0548 Rev 4 lists no
  device-mode SOF erratum (2.16.3 and 2.16.5 are host mode). Tests in `v4/tests.rs` on the simulated FNR.
  `bedrock_sync::sof` (feature `sof`): `SofTrack` unwraps the frame number by local time, keeps the earliest sample
  per 128-frame window, fits the rate over up to 65 s, restarts on gap / jump / late run, `local_at`, `map`,
  `steer` (a frame-referenced host point as a `Steer`); module docs carry the host-side meaning. Host tests: an
  HSI 2000 ppm off with one-sided latency fitted within 1 ppm and frame times within 10 µs through 30 wraps, gaps,
  another host, and a `SharedClock` steered from frames within 10 µs of the host's frame times. Example
  `g0b1_loopback --features sof` (embassy-time stamps, a `SofTrack` task). At opt-level z, cycles counted from
  the disassembly (Cortex-M0+ timings, zero wait states): the time is read 94 cycles after the interrupt request
  (15 entry + 79), the SOF branch costs 79, a SOF-only interrupt 210 plus entry and exit; bedrock_usb code +152 B,
  the example +3.9 KiB with embassy-time, `SofTrack` (1.0 KiB) and the 64-bit division. On the way: the
  registration read without two `memcpy` copies (226 cycles before the first flag on every interrupt). Portwright's
  CRS (HSI48 trimmed from SOF) only locks the USB kernel clock's rate to the frames: it gives no timestamp and no
  frame number, so it doesn't replace this. Open: the wire_weaver side (a `FrameMap` in `ww_timebase::Clock`,
  `ww_clock_sync` fitting frames per host controller), the stamp latency and its spread measured on hardware
  (USBD-7).
- 🧪 **USBD-11 usb_v1 / v2 port**: `bedrock_usb::v1` for the peripherals without `USB_BCDR`, and F0 / L0 in
  `v3::Family`. stm32-metapac 21 sorts the chips as: usb_v1 with `usbram_16x1_512` (F102 / F103, F302 / F303
  xB/xC, L100 / L15x / L162), usb_v1 with `usbram_16x2_512` (F373), usb_v2 (usb_v1 plus `USB_LPMCSR`) with
  `usbram_16x2_1024` (F302 / F303 xD/xE), and usb_v3 (with BCDR) for F04x / F07x and L05x..L08x besides G4, L4, WB,
  L5. So F0 and L0 are `v3::Family::F0` / `L0` (addresses from RM0091 Rev 10 Table 1, RM0367 Rev 8 Table 3; no
  VDDUSB switch), and `v1::Mmio<A>` serves the rest with the SRAM spacing as a type: `Spaced512` ("1 x 16 bits /
  word": each half-word at the start of a 32-bit word, RM0008 Rev 21 §23.5.3 "the actual memory location address
  must be multiplied by two"), `Packed512` (F373), `Packed1024` (F303xD/E). The driver, endpoints, `Usb` and layout
  are usb_v4's unchanged; register and SRAM access is one `Bus16` + `regs16!` (`half.rs`) shared with `v3::Mmio`.
  No DPPU there, so `Regs::set_pull_up` replaced `bcdr` / `set_bcdr` (usb_v4 / v3 keep the BCDR read-modify-write)
  and `v1::PullUp` says what connects DP: `External` (a fixed 1.5 kΩ, the blue pill), `Gpio` (BSRR address, pin,
  level; `v1::embassy::gpio_pull_up` sets it up) or `L1Syscfg` (SYSCFG_PMC USB_PU, RM0038 Rev 18 §8.5.2). RM0008
  Figure 221 puts a double-buffered OUT endpoint's buffer 0 in the transmit half of its table entry, as the driver
  does (USBD-7's open question on RM0444 Table 228). Errata read: ES0125 Rev 16 §2.13.5 (L151x6/8/B) and ES0241
  Rev 6 §2.14.5 (L15xxC) have the 800 ns CTR erratum, as ES0251 Rev 6 §2.16.4 (L05x / L06x) does: the wait stays
  everywhere; ES0125 §2.13.6 / ES0241 §2.14.6, the L1's internal pull-up measures 0.81-0.95 kΩ, workaround a
  GPIO-switched external one; ES096 Rev 15 §2.12.4 (F103), COUNTn_RX one short at max packet size below 13 MHz APB1
  (the firmware's clocks); the false-wakeup, ESOF and CRC16 ones need nothing now; ES0204 Rev 11 (F303xB/C), ES0261
  Rev 5 (F303xD/E) and ES0189 Rev 6 (F373) have no USB section, ES0223 Rev 6 (F072) only APB, ESOF, CRC16 and BCD
  ones. tSTARTUP 1 µs in DS5319 Rev 20, the F303xD/E and L151x6/8/B datasheets. `v1::embassy::new` (RCC, DP / DM on
  their AF where the chip has one, `InterruptHandler<T, A>` on the low-priority vector, the `Access` checked against
  the PAC's spacing); feature `stm32f1` for embassy's AFIO pin traits, which have no AF number (the F1 takes the
  pins by itself, RM0008 Table 29). Tests: `v1/tests.rs` on memory laid out like the chip (spaced and packed SRAM,
  start-up table, GPIO pull-up, `on_interrupt::<A>()`), compile-fail doctest for three double-buffered endpoints in
  512 bytes (two fit), `tests/v1_metapac.rs` (F103C8) and `tests/v2_metapac.rs` (F303RE) against stm32-metapac.
  `examples/f103_loopback` (blue pill, 72 MHz from the 8 MHz crystal, APB1 36 MHz, the G0B1 example's device in
  408 of the 512 bytes) is built by `just lint` at z and 3: bedrock_usb 8286 B at z, 9616 B at 3 (`.text` 17.3 /
  25.1 KiB for the image); deepest stack from Reset 256 B, `USB_LP_CAN1_RX0` 368 B (88 B frame), the USB task's
  poll 168 B (480 B deepest). SOF timestamps (USBD-10) come with the shared driver (`regs16!` reads FNR, `v1::Sof`),
  and `v1::on_interrupt::<A>()` reads the one-shot `Registration` in place, on the `Access`-free half of `Mmio`. The glue builds for F072, L053, F103, F303VC, F303RE, F373 and L151 (embassy-stm32 0.6
  needs its `time` feature on the L1). Not run on hardware yet (USBD-15).
- 📋 **USBD-13 H7 OTG hardware test**: USBD-8's `h725_loopback` (pins and clocks adapted) on B135 with its USB3315:
  enumeration at high speed and, through a full-speed hub, at full speed, on Linux and Windows; `bedrock-usb-ch9`;
  loopback rates; whether the receive FIFO needs embassy's 30 extra words (`RX_EXTRA_WORDS`); how long the global
  OUT NAK takes when `stop_out` pops the pattern in place.
- 📋 **USBD-14 OTG multi-packet transfers**: IN and OUT transfers of several packets (PKTCNT > 1) so the core
  moves a whole buffer without the CPU between packets, for high-speed bulk throughput; DMA after that.
- 📋 **USBD-12 usb_v3 hardware test** (nothing waits on it): `examples/g474_loopback` on a Nucleo-G474RE (and an
  L4 or WB board for the AF and VDDUSB path): enumeration on Linux and Windows, `bedrock-usb-ch9` (USBD-6),
  loopback rates, the CTR-to-read delay measured as USBD-7 does on the G0.
- 📋 **USBD-15 usb_v1 hardware test** (nothing waits on it): `examples/f103_loopback` on a blue pill (and an L1 or
  F303 board for the AF and pull-up paths): enumeration on Linux and Windows, `bedrock-usb-ch9` (USBD-6), loopback
  rates, the reconnect after a flash (PA12 low for 10 ms), whether a full 64-byte OUT packet reads 64 at APB1 36 MHz
  (ES096 §2.12.4).
- 🧪 **USBD-16 CDC-NCM class with an embassy-net driver**: `bedrock_usb::ncm` (feature `ncm`), for Portwright's web
  API. `ncm_function!` writes the function: communication interface with the notification endpoint, data interface
  with an empty setting 0 and the bulk pair in setting 1, compatible ID `WINNCM` for Windows' own driver.
  `State<NTB, RX, TX>` is the static with every buffer; `split` gives the EP0 handler, the `Runner` task and the
  embassy-net `Device`, which reads and writes frames in those buffers. Blocks (NTB16) from the host are checked
  whole, tables included, before a frame is handed out; a bad one is dropped and counted with its reason
  (`Stats`). A block ends at its `wBlockLength`, a short packet or a full buffer, so Windows' missing zero-length
  packet is no stall. With no free buffer the endpoint NAKs. One frame per block to the host; no NTB32, no CRC mode;
  the packet filter request is accepted and not applied. The module docs compare it with embassy-usb's `cdc_ncm`.
  Tests: descriptors by hand on Portwright's endpoint map, class requests and both directions on the simulated
  usb_v4, each bad field, 60,000 random and mutated blocks, 4,000 random packet streams with a good block after each.
  `examples/g0b1_ncm` (vendor loopback beside NCM on EP5 / EP7; ping and a UDP echo at 169.254.77.1): 53.9 KiB of
  flash at opt-level z, 65.3 KiB at 3, of which `ncm/` 3568 B / 2884 B and smoltcp 7.3 / 7.0 KiB; static RAM 15.2 KiB,
  of which `State<2048, 2, 2>` 7280 B and its task 768 B. Stack from `bedrock-lint frames` at z: the NCM task 856 B, the
  network task 912 B, `USB_UCPD1_2` 376 B, calls through pointers not followed. Not run on hardware yet (USBD-17).
- 📋 **USBD-17 NCM hardware test**: `examples/g0b1_ncm` on a Nucleo-G0B1RE: the in-box driver binds on Linux, macOS
  and Windows 11 (and what Windows 10 does with `WINNCM`), ping and UDP echo at every size around a multiple of 64,
  throughput, unplug and replug under load, `bedrock-usb-ch9` (USBD-6). Open question: whether a device-level
  `WINUSB` compatible ID (`ww::MS_OS_20`) keeps Windows from splitting a composite device and so from binding NCM;
  the example gives `WINUSB` to its function only.
- 🧪 **USBD-18 CDC-ACM serial port class**: `bedrock_usb::acm` (feature `acm`), for Portwright's plug UART.
  `acm_function!` writes the function: communication interface 02h / 02h / 00h with the notification endpoint, data
  interface with the bulk pair. No MS OS 2.0 compatible ID: Usbser.sys binds by class and subclass. `State::split`
  gives the EP0 handler, `Notify` for the notification endpoint and `Port` with the line coding, DTR, breaks and the
  count of opens. A line coding the firmware's check turns down is stalled and counted, and the old one stays. The
  carrier is told once per open and never dropped; receive errors go out as SERIAL_STATE. The firmware moves the
  bytes on the bulk endpoints itself. `Item::CdcCallManagement` is new in `desc`. Tests: descriptors by hand, every
  request and notification on the simulated usb_v4. Not run on hardware: enumeration on Linux, macOS and Windows 11
  inside a composite device, a terminal's open, line change, break and close, `bedrock-usb-ch9` (USBD-6).

## Dropped and superseded

- **BOARD-2 `bedrock-board check`**: moved to spirit_level as TIER-5 `board-lints` (`brd-1` to `brd-7`, run by
  `spl check`); the command and the model's checks are removed. The model itself followed: `bedrock_board_model`
  is spirit_level's `sl_board_model` (BOARD-1 stays the schema's record).
- **MAP-14 Two MCU pins on one net in the pin table** (B200A's GP26 / GP34, GP30 / GP39): superseded by MAP-11,
  which fixed the same for the B135B; `pins.rs` test `two_rp_pins_on_one_net_get_a_row_each` covers the RP case.
- **BLD-7 Git hook** that replaces path dependencies with git links before pushing: superseded by BLD-8 (git
  dependencies, patched to the sibling checkout for local work).
- **TPL-70 `board_pins.rs` RP pin names / `blink()` wrap**: found independently building `pico` (TPL-62), same
  session as `pico2` found and fixed the identical two bugs as TPL-63; TPL-63's fix (the generic `` | ` `` row
  filter plus the `= EXPR` split, and `blink()`'s length-checked one-liner) is the one kept, landed on main first.
