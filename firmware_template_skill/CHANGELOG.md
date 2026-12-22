# Changelog

Changes to the firmware template (generator, templates, data) that matter for generated firmware. Newest first.
Generated projects record the version and git commit they came from in `bedrock_fw.json`; an upgrading agent
reads the entries newer than that version (see the generated `AGENTS.md`).

Each entry: what changed, and **Upgrade notes** — how an existing firmware picks it up, which answers/options are
involved, what needs a hardware test. Add an entry (bump the version) for every change that alters generated output
or options; purely internal refactors only need a line under the next version.

## [Unreleased]

- Generated CI has the standard shape: `just lint` and `just test`, on `next` too, with pinned actions and tools; a root `rust-toolchain.toml` names the toolchain.

  Upgrade notes (`--host`): take `.github/workflows/` and the root `rust-toolchain.toml`; the branch list names the default branch and `next`.

- `just setup` installs probe-rs on Windows from PowerShell 7 too. Upgrade notes: take the two lines after `parse_args` from `scripts/setup.py`.

## [0.6.0] - 2026-12-13

- With `--settings`, `--wire-weaver` and `--ww-transport usb`, the USB interface string carries the label from the settings store (`ww:<crate>@<ver> h=<hash> l=<label>`), so `ww list` shows it without opening the device (TPL-84). `src/ww.rs` builds it at boot with `wire_weaver::api_id::with_label`, for both `--usb-stack` values. Without `--settings` or over RTT the output is unchanged.

  Upgrade notes (firmware with `--settings`, `--wire-weaver` and USB): in `src/ww.rs` add `use wire_weaver::api_id::{USB_STRING_MAX_CHARS, with_label};` and `static API_ID_BUF: StaticCell<[u8; USB_STRING_MAX_CHARS]> = StaticCell::new();`. In `start()`, before `state` moves into `server_task`, add `let api_id = with_label(server_impl::API_ID, &state.settings.get().label, API_ID_BUF.init([0; USB_STRING_MAX_CHARS]));` and pass `api_id` to `usb_init*` instead of `server_impl::API_ID`. With `--usb-stack bedrock`: `api_id: Str::Runtime` in `DEVICE`, `struct Strings { api_id: &'static str }`, which answers `bedrock_usb::desc::STRING_FIRST_INTERFACE` with it, and `Usb::new(driver, Strings { api_id })`. A firmware that added other interface strings in front takes the index of the WireWeaver interface instead. Costs 126 bytes of RAM. No answers/options involved. Hardware test: set a label, reset, `ww list` shows it; with an empty label the string is as before.

- `build.rs` passes its stdout to `ww_firmware_info::build::emit`, which writes to a given writer since ww_stdlib c5c0602.

  Upgrade notes (firmware with `--wire-weaver`): in `build.rs`, `ww_firmware_info::build::emit();` becomes `ww_firmware_info::build::emit(std::io::stdout().lock()).unwrap();`. Without it the firmware does not build against the new ww_stdlib. No hardware test needed.

- Generated firmware and host crates build against wire_weaver main again (`#[effect]` required, SRV-66 event queue, CLT-93 typed details, CLT-77 stream sessions). The API crate declares effects: `led_on` / `led_off` `actuate`, `Settings::led_at_boot` `persist`, `Settings::reset` `persist, destructive`. `ServerState`'s backend takes `&mut EventQueue<'_, Self::Lock>` with `type Lock = NoopRawMutex`. Common errors' `reason` is `Detail::text(..)`. The client's `info()` returns `DeviceApiInfo` by value, and the log stream reads `session.ended` from `StreamEvent::Resumed`.

  Upgrade notes (firmware with `--wire-weaver`): add the four `#[effect(..)]` lines to the API crate and save a new snapshot (`ww api check` names the bump). In `src/ww.rs`, import `EventQueue` and `NoopRawMutex` from `wire_weaver` instead of `MessageSink`, add `type Lock = NoopRawMutex;` and change `process_bytes`' `out` to `&mut EventQueue<'_, Self::Lock>`. In `src/ww/leds.rs`, `src/ww/clock.rs` and `src/ww/can.rs`, `reason: MaxLen::new_unchecked(..)` becomes `reason: Detail::text(..)`. With `--host`: `info()` returns `DeviceApiInfo` (callers pass `&info`), and `device.rs` matches `StreamEvent::Resumed { cursor, session, .. }` with `session.ended`. Needs embedded_bedrock with the same fix for `bedrock_sync`. Wire unchanged, no hardware test needed.

- With `--settings` the firmware crate declares wire version `w1.0` (`[package.metadata.wire_weaver]` in `Cargo.toml`): its settings group `DeviceSettings` is a stored type, and `#[derive(Settings)]` does not compile a group on `w0` or without a wire version (wire_weaver EVO-99). Upgrade notes (firmware with `--settings`): add `[package.metadata.wire_weaver]` with `wire = "w1.0"` to the firmware crate's `Cargo.toml`, or a later line if a group's records already broke once. Records stored before keep their bytes. Without it, the firmware does not compile against the new wire_weaver.

- Board preset `donguru_b153a` is now `portwright_b153a`, matrix entry `g0portwright` (TPL-60). Upgrade notes: a B153A firmware made with `--board donguru_b153a` changes `bedrock_fw.json` to `--board portwright_b153a`; the preset now generates the CLI `portwright` and USB strings `vhrd.tech` / `Portwright`.
- Generated Python bindings: `boot_state` keeps one shape under rustfmt for any board name length (the `g0portwright` host-fmt step failed). Upgrade notes: take the two lines from `suite/py/src/lib.rs.j2`.
- WireWeaver's layering split (wire_weaver, ww_base, ww_stdlib, ww_tools): generated manifests take each WireWeaver crate from its repository (`ww_si`, `ww_date_time`, `ww_error`, `ww_version` from ww_base; the standard APIs from ww_stdlib; framework crates from wire_weaver). The API crate takes `ww_api` instead of `wire_weaver` and writes `use ww_api::prelude::*;`. Common errors leave the API error enums: handlers return `Error<'_, E>` (`wire_weaver::Error`, `Common` or `Api`) for items with an error type and `CommonError` for items without one; `Settings::led_at_boot` and `Settings::reset` lose their `CommonError` type (`#[errors(CommonError(Fault))]`). The suite client reports a common error as `Error::Device` and `write_plain` writes properties without an error type. `ww` installs from ww_tools (`cargo install --git https://github.com/vhrdtech/ww_tools ww`). A local `--ww-src` names the wire_weaver checkout with ww_base and ww_stdlib beside it, and every manifest gets one `[patch]` per repository for the crates the build reaches.

  On parts with less than 64 KiB of RAM the log stream's store (`STORE_LEN` in `src/log.rs`) is 1.5 KiB, was 2 KiB: the server task grew with the common errors and an L073 / F103CB dev build ran out of RAM.

  Upgrade notes (firmware with `--wire-weaver`): in every manifest, `git = "https://github.com/vhrdtech/wire_weaver"` becomes `ww_base` for ww_si, ww_date_time, ww_error and ww_version and `ww_stdlib` for ww_board_info, ww_can_bus, ww_counters, ww_defmt_logger, ww_dfu, ww_firmware_info, ww_gpio, ww_indication, ww_log, ww_pin_diag, ww_report, ww_uid and ww_user_info; then `cargo update` in `firmware/` and the root. API crate: `wire_weaver` becomes `ww_api` (dependency, `std` and `defmt` features, the `use` line); `property!(rw led_at_boot: bool, CommonError<'i>)` becomes `property!(rw led_at_boot: bool)`, `fn reset() -> Result<(), CommonError<'i>>` becomes `fn reset()`, both with `#[errors(CommonError(Fault))]`: a new wire line of the API (`ww api check` asks for it), save its snapshot with `ww api save`. `src/ww/device.rs`: `CountersError`, `LogError` and `ClockError` (`src/ww/clock.rs`) become `CommonError`; `UserInfoError<'_>` becomes `Error<'_, UserInfoError>` (`SetError(Error::Api(UserInfoError::TooLong { max: Bytes::new(..) }))`, `SetError(Error::Common(e))`), `UserInfoCaps` takes `NameMax::bounded(..)` / `NotesMax::bounded(0)`, boot handlers return `Error<'_, DfuError>` (`confirm().map_err(Error::Api)`); getters and setters of `Indication`, `variant`, buttons and CAN status answer `GetResult<T, CommonError<'_>>` / `SetResult<CommonError<'_>>` instead of `()`. `src/ww/can.rs`: `CanError<'_>` becomes `Error<'_, CanError>`, `wrong_state` builds `Error::Common(..)`. `src/ww.rs` (`--pins`): `pins_set` / `pins_read` take `point: Index<TestPoint, u16>` and answer `Error<'_, PinDiagError<'_>>` (`.map_err(Error::Api)`). Client: `UserInfoErrorOwned` becomes `UserInfoError`, `CanErrorOwned` becomes `CanError`, `call_fallible` and `write` match `CallError::Common`, items without an error type go through `call` / `write_plain`. Wire of the standard APIs: new lines in ww_stdlib (common errors in the protocol); flash a firmware and host built from the same template version together. No hardware test needed beyond a smoke test of `info`, `label` and `settings`.

- wire_weaver's typed shared time in ww_timebase (wire_weaver 69fa1dc18): with the shared clock (`--clock-sync`), `src/ww/clock.rs` answers `Clock::shared_now` as `Option<UnixMicros<u64>>` (bedrock_sync's `ClockServer::shared_now` returns it), and the suite client reads it with `.get().get()` and `SyncStatus::slew` (a typed `Micros<i32>`, was `slew_us`) with `.get()`.

  Upgrade notes (firmware with the shared clock): needs bedrock_sync with the typed `shared_now`. In `src/ww/clock.rs`, `clock_shared_now` returns `RpcResult<Option<UnixMicros<u64>>>` (`UnixMicros` from `ww_timebase`). In the client, `clock_check` maps `shared` with `t.get().get()`, `status_line` and the Python `sync_status` read `s.slew` with `.get()` instead of `s.slew_us`. Wire unchanged, no hardware test needed.

- wire_weaver CLT-62 (`WwClient::try_from_cmd` is the required method): the suite client implements `try_from_cmd` and answers `Ok(Self { cmd })`.

  Upgrade notes (firmware with `--host`): in `client/src/lib.rs`, `fn from_cmd(cmd: Commander) -> Self { Self { cmd } }` becomes `fn try_from_cmd(cmd: Commander) -> Result<Self, wire_weaver_client::Error> { Ok(Self { cmd }) }`. Firmware unchanged, no hardware test needed.

- wire_weaver STD-115 (resource paths as `ResourceIndex`): with `--can`, `src/ww/can.rs` takes `index_chain: [ResourceIndex; 1]` (`ww_client_server::ResourceIndex`) and reads the channel with `index_chain[0].get().0`.

  Upgrade notes (firmware with `--can`): in `src/ww/can.rs`, every `[UNib32; 1]` index chain becomes `[ResourceIndex; 1]`, `use ww_client_server::ResourceIndex;` joins the imports, and `index()` returns `index_chain[0].get().0 as usize`. Wire unchanged, no hardware test needed.

- wire_weaver EVO-65 (ww_dfu typed numbers, `NodeInfo` with `app: Option<ImageInfo>` and `security_floor`): the suite client's `node_lines` shows the app image (version, product id, security counter), the security floor and the last result's version, or `none`.

  Upgrade notes (firmware with `--host` and the ROM bootloader update node): take the new `node_lines` in `client/src/lib.rs`; `n.app_version`, `n.product_id` and `n.version_floor` no longer exist. The `info` output's update-node lines change from `app version` to `app image` and `floor`. Firmware unchanged (bedrock_rom_boot answers the new `NodeInfo`), no hardware test needed.

- wire_weaver EVO-58 (typed, bounded calendar fields in ww_date_time): the suite client's `firmware_line` reads the build time's seconds, month and day with `.get().value()`.

  Upgrade notes (firmware with `--host`): in `client/src/lib.rs` `firmware_line`, `built.time.secs.value()`, `built.date.month.value()` and `built.date.day.value()` become `.get().value()`. Firmware unchanged, no hardware test needed.

- wire_weaver's typed `CommonError::InvalidArgument::arg` (`Index<Argument, u8>`, wire_weaver f817d9f1b): `src/ww/leds.rs` writes `arg: 0.into()` in the identify refusal.

  Upgrade notes (firmware with `[[leds]]` and `--wire-weaver`): every `CommonError::InvalidArgument { arg: N, .. }` becomes `arg: N.into()`. Wire unchanged, no hardware test needed.

- wire_weaver's typed boot counts and counter offsets (ww_firmware_info, ww_counters, wire_weaver fabddb980): `src/last_reset.rs` hands `boots_since_crash` over as a `Count<Boot, u32>`, `src/ww/device.rs` answers `LastReset::boot_count` as a `Count<Boot, u32>` and takes `Counters::read`'s `offset` as an `Index<Word, u16>`. The suite client reads both with `.get()`; `Board::boot_count` still returns a `u32`.

  Upgrade notes (firmware with `--wire-weaver`): in `src/last_reset.rs` `record()`, `crash.map_or(0, |c| c.boots_since)` gets `.into()`; in `src/ww/device.rs`, `device_last_reset_boot_count` returns `RpcResult<ww_firmware_info::Count<ww_firmware_info::Boot, u32>>` with `.into()`, and `device_counters_read` takes `offset: Index<Word, u16>` (imported from `ww_counters`) and passes `offset.get()` to `read_words`. In the client, `r.boots_since_crash` becomes `r.boots_since_crash.get()` and `boot_count` maps its answer with `.get()`. Wire unchanged, no hardware test needed.

- `bedrock_can::TxPlan::len` is a typed CAN FD length (exact_units `OneOf<CanFdLengths>`, DEV-17): with `--can`, `src/can.rs` `tx_frame` takes `plan.len.get()` for `TxFrame::len`.

  Upgrade notes (firmware with `--can`): in `src/can.rs` `tx_frame`, `len: plan.len,` becomes `len: plan.len.get(),`; the firmware stops building against a bedrock_can with this change until it does. No answers/options involved; frame lengths on the bus are unchanged, no hardware test needed.

- wire_weaver STD-114 (`ww_can_bus` typed numbers, wire `w2.0`) in the `--can` firmware and its host client (DEV-19). `src/can.rs` hands mcan the bit timing's plain numbers (`.get()` on the typed segments and prescaler) and logs the bit rates with `bedrock_can::bit_rate`. `src/ww/can.rs` answers `tx_abort` as a `Fixed<Frame, One, u32>`, the error log and the TDC value as `Fixed`s, and a received frame's filter as a `FilterIndex`. In the suite client (`client/src/can.rs`), `Setup::sample_point`, `Setup::data`'s sample point and `parse_sample_point` are a `Share` (‰, `Range<0, 1000>`), FIFO numbers are `FifoIndex`, and `timing_text` takes the rate of segments through `Hertz`. Firmware size does not change for CAN: in the h7can matrix firmware the CAN code (src/can.rs, src/ww/can.rs, bedrock_can, ww_can_bus, mcan) is 17,130 B before and 16,952 B after (scratch builds, the same third-party versions). The whole firmware grows from 140,512 B to 140,600 B of .text + .rodata (+88 B, exact_units a413902), outside CAN: wire_weaver's EVO-58 time-of-day bounds (+96 B), EVO-65 `NodeInfo` serializer (+56 B) and 88 B of its constants, against a smaller integer scaling path.

  Upgrade notes (firmware with `--can`): take the new `mcan_config` and the `info!` line after `apply` in `src/can.rs`, and `can_tx_abort`, `can_protocol_status` and the `filter` of the received frame in `src/ww/can.rs` (imports `FilterIndex`, `ww_si::{Fixed, units}`, `ww_si::prefix::One`). In the client, take the new `Setup`, `to_config`, `parse_sample_point`, `parse_filter`, `filter_config` and `timing_text`; code that sets `setup.sample_point` from a number wraps it in `Share::try_new`. Needs bedrock_can with `bit_rate` and a wire_weaver with STD-114 (`cargo update -p wire_weaver`); the rest of the template's move to that wire_weaver is a separate step. No answers/options involved, no hardware test needed: the bit timing and the frames sent are unchanged.

- wire_weaver EVO-31 and EVO-25: the API crate's `Cargo.toml` gets `[package.metadata.wire_weaver] wire = "w1.0"`, and `src/ww.rs` passes the API's `*_WIRE_VERSION` to `LinkConfig::new` (second argument, after the full GID). Also with `--usb-stack bedrock`, `Usb` is `Usb<Desc, Driver<Desc, Mmio>, Strings>` (bedrock_usb's `Backend` trait).

  Upgrade notes: add the `[package.metadata.wire_weaver]` table to the API crate's `Cargo.toml` (`wire = "w1.0"` for an API not published before; the line of its last release otherwise), and in `src/ww.rs` `link_config()` add `<api>::<TRAIT>_WIRE_VERSION,` after the `*_FULL_GID` line (`cargo update -p wire_weaver` first). Needs a wire_weaver with EVO-25 / EVO-31. No answers/options involved, no hardware test needed.

- `--usb-stack bedrock` (TPL-82): with `--wire-weaver --ww-transport usb --embassy main` on STM32G0B1 / G0C1, `src/ww.rs` serves the API on bedrock_usb instead of embassy-usb and embassy-stm32's driver: the device is a `const` (`DEVICE`, descriptors and the endpoint / USB SRAM layout checked at compile time), `ww_function!` writes the WireWeaver function, `ww_device::Server` runs on `bedrock_usb::ww::Sender` / `Receiver` (EP1 OUT, EP2 IN, double buffered), the serial number is the chip's unique id. `main.rs` passes the core clock to `ww::usb_driver`. The default stays `--usb-stack embassy`, its output is unchanged. Also: the `[patch]` block of `--ww-src` builds names `shrink_wrap`, `ww_device` and `ww_link` too, so path builds no longer get a second `shrink_wrap` through bedrock's git dependencies.

  Upgrade notes: nothing to do for existing firmware. To move one to bedrock_usb: set `usb_stack` to `bedrock` in the answers and regenerate `src/ww.rs`, and take `bedrock_usb` (features `ww`, `embassy-stm32`, `embassy-time`) and `ww_device` instead of `wire_weaver_usb_embassy` in `Cargo.toml`, plus the extra argument of `ww::usb_driver` in `main.rs`. Needs a wire_weaver with the USB constants in `ww_link` (TR-23). Hardware test: enumeration on Linux and Windows, `ww list`, a call (USBD-7 covers the stack itself).

- docs: internal references removed (board preset `url` values no longer point at a private hardware repo, comments generalized)

- wire_weaver STD-102 and SRV-56 (ww_si on the exact_units integer kernel, `LinkConfig::new` takes the image facts): `src/ww.rs` passes `server_impl::image_facts()` to `LinkConfig::new` (after the API hash), and the CAN suite client (`client/src/can.rs`) reads a frame time with `to_in::<i128>(Micro, Truncate, Checked)` instead of `to_i128_in`.

  Upgrade notes: in `src/ww.rs` `link_config()` add `server_impl::image_facts(),` between `server_impl::api_hash()` and `ww_client_server::COMPACT_VERSION`; firmware code calling `Quantity::to_u32_in`, `to_i32_in`, `to_i128_in`, `to_u32_wrapping_in` or `with_prefix` follows the table in wire_weaver's `ww_si` CHANGELOG (STD-102: `to_in::<T>(prefix, Rounding, Overflow)`, `rescaled_exact`). Needs a wire_weaver with STD-102 and SRV-56 (`cargo update -p wire_weaver -p exact_units`). No answers/options involved, no hardware test needed.

- RP crash capture survives the reset (ROB-14): `src/last_reset.rs` reads `CHIP_RESET` only when the marker in `WATCHDOG.SCRATCH1` says a chip-level reset happened since the last boot (`bedrock_crash::rp::chip_reset_fresh`), and writes the marker. Before, `HAD_POR` from the power-up stayed set across `SYSRESETREQ`, every reset read `PowerOn` and the crash record was wiped: a panic image reset-looped without ever showing the panic (B200, RP2350). `src/boot.rs` writes `bedrock_crash::rp::UPDATE_PENDING` there before `reset_to_usb_boot`, so the first boot after a BOOTSEL flash reports `Updated` (the ROM erases RAM before BOOTSEL, the record can't carry it). STM32 output unchanged.

  Upgrade notes (RP firmware with crash capture): needs `bedrock_crash` with ROB-14. In `src/last_reset.rs` `reset_cause()`, take the new body: read `WATCHDOG.SCRATCH1` first, write `CHIP_RESET_SEEN`, read `CHIP_RESET` only when `chip_reset_fresh`, and set `updated: bedrock_crash::rp::update_pending(scratch)` in `ResetFlags` (an RP235x firmware that lists every field fails to build until it does). With `--wire-weaver`, add the `UPDATE_PENDING` write before `reset_to_usb_boot` in `src/boot.rs` (or wherever the firmware enters BOOTSEL). A firmware that uses `WATCHDOG.SCRATCH1` itself moves that to SCRATCH0. Hardware test: power-on, then a forced panic: the next boot reads `Panic`, not `PowerOn`; a BOOTSEL flash reads `Updated`.

- `device.board.set_reworks` omitted (TPL-72): wire_weaver STD-98 adds the optional `BoardInfo::set_reworks`;
  `app/src/ww.rs.j2` adds it to `omit` next to `device.board.REWORKS` (neither is served by generated firmware).

  Upgrade notes: regenerate `src/ww.rs` (or add `"device.board.set_reworks"` to its `omit` by hand); otherwise the
  firmware stops building once STD-98 lands on wire_weaver main. No answers/options involved, no hardware test
  needed.

- No `defmt::Debug2Format` in generated firmware (TPL-81): `src/settings.rs` (settings read, write, erase ahead) and `src/ww/device.rs` (settings save) log the `ww_settings` error with `{}` through its `defmt::Format`, `ww_ecc_flash` gets its `defmt` feature with `--log defmt`, and the HardFault handler logs pc, lr, xpsr, r0-r3 and r12 as hex words instead of `ExceptionFrame`'s Debug. `Debug2Format` pulled core::fmt's Debug machinery and every variant name into flash. portwright release: 146,804 B → 140,756 B (−6,048 B) for the settings errors, → 140,048 B (−708 B) for the HardFault line.

  Upgrade notes: in `src/settings.rs` and `src/ww/device.rs` replace `Debug2Format(&e)` with `e` (drop the `Debug2Format` import), add `"defmt"` to the `ww_ecc_flash` features, and take the new `error!` line of the HardFault handler in `src/main.rs`. A firmware with its own `Debug2Format` calls gains the same way where the type has `defmt::Format`.

- Flash diet of the toolchain (TPL-81): generated firmware builds on a pinned nightly by default, with core built at the firmware's opt-level, no home paths in the binary and release builds without panic locations. Measured on portwright (STM32G0B1CE, WireWeaver over USB, release, llvm-size text + data), step by step:

  | step | flash B | change |
  |---|---:|---:|
  | stable 1.99.1 (before) | 159,048 | |
  | pinned `nightly-2026-11-02` | 165,704 | +6,656 (the nightly's prebuilt core is larger) |
  | `trim-paths = "all"` | 163,820 | −1,884 |
  | `-Zlocation-detail=none` in release | 150,548 | −13,272 (`line,column` would be −3,656, `file` −7,664) |
  | `build-std = ["core"]` | 147,964 | −2,584 |
  | `optimize_for_size` | 146,804 | −1,160 |
  | total | | −12,244 (−7.7 %) |

  Measured and left out: `--panic-immediate-abort` −13,936 B more (now an option, see below), lld `--icf=all` −604 B (may fold defmt's one-byte string symbols), `-Zmerge-functions=aliases` −16 B.

  What the generated files get with `--toolchain auto` (the default; ESP keeps its own toolchain):
  - `rust-toolchain.toml`: `channel = "nightly-2026-11-02"` (`nightly` in `scripts/data/versions.toml`), components rustfmt, clippy and rust-src. It used to pin whatever nightly the generating PC had, with `--nightly` only.
  - `Cargo.toml` (app and bootloader): `trim-paths = "all"` in the dev and release profiles. It is stable in this nightly's cargo, so no `cargo-features` line. Panic locations and debug info name `src/...`, `/cargo/git/<hash>/<rev>/...`, `/cargo/registry/<hash>/<crate>-<version>/...` and `/rustc/<hash>/...`.
  - `.cargo/config.toml`: `[profile.release] rustflags = ["-Zlocation-detail=none"]` with `[unstable] profile-rustflags = true` (dev builds keep the locations), and for the app `build-std = ["core"]`, `build-std-features = ["optimize_for_size"]`. The bootloader has no build-std, as before.
  - The unused `assign-resources` dependency is gone (embassy on Cortex-M; the nightly cargo warns about it).
  - A panic no longer says where in its message. `bedrock_crash` now keeps the return addresses of the call chain for a panic (ROB-13); the host names the site from them and the ELF.

  Options: `--toolchain auto|nightly|stable` replaces `--nightly` and `--build-core`; `--toolchain stable` gives the old output. `--panic-immediate-abort` is now `panic = "immediate-abort"` in the release profile with `cargo-features = ["panic-immediate-abort"]` (the build-std feature of that name is gone from core) and needs the nightly. The matrix checks every Cortex-M ELF for home or cargo paths (`dev-paths`, `release-paths`); new entries `g0stable` and `g0pia`.

  Upgrade notes: the answers `nightly` and `build_core` become `toolchain` (`auto`, or `nightly` where either was true); `check-answers` shows it as MERGED. Take the new `rust-toolchain.toml`, the two `trim-paths` lines per profile, the `[profile.release]` and `[unstable]` blocks of `.cargo/config.toml`, and drop `assign-resources` if the firmware doesn't use it. Then `rustup toolchain install` in the firmware directory, and in CI add `rustup toolchain install` in the firmware directory before the first cargo command (a `dtolnay`/`actions-rust-lang` step for stable does not read the firmware's toolchain file). The firmware must take a `bedrock_crash` with ROB-13 (a `cargo update -p bedrock_crash`) or panics lose their location without the call chain that replaces it. Check: release flash before and after, and `strings <elf> | grep -c /home/` is 0. A firmware that must stay on stable answers `--toolchain stable`.

- Lessons, defmt buffer, named time driver (TPL-73):
  - The generated `AGENTS.md` has a *Lessons from other boards* section linking embedded_bedrock's review checklist, bring-up checklist and checks (`book/`, on main).
  - `.cargo/config.toml` always sets `DEFMT_RTT_BUFFER_SIZE` (default 1024, `--rtt-buffer`), with a comment, instead of a commented-out hint.
  - STM32 embassy firmware without a breathing LED names its time driver (`time-driver-tim4`, else the first general-purpose timer the chip has) instead of `time-driver-any`.

  Upgrade notes: optional. Add the section to `AGENTS.md`; uncomment or add `DEFMT_RTT_BUFFER_SIZE = "1024"` in `.cargo/config.toml`; replace `time-driver-any` in `Cargo.toml` with the named timer only if nothing else uses that timer (check `--can` firmware: the driver's interrupt must not be shared). Hardware test not needed for the first two; the third changes which timer runs embassy-time, so run the firmware once.

- Board preset `portwright_b153a` (TPL-60): `--board portwright_b153a` generates firmware for the Portwright B153A
  (STM32G0B1CET6, LQFP48, rev A): WireWeaver over the MCU's own USB behind the board's USB2512B hub, settings,
  counters, backup counters, the host crates with the CLI `portwright`, `pins` on every free pin (J101's I/O lines, the
  plug's SBU and A2 / B2 pins), HSI16 through the PLL to 64 MHz, the LEDs LD101 (red, PF0, TIM14) and LD102 (green,
  PF1, TIM15) with embassy's time driver on TIM4, ROM boot over the hub, the board map from the B153A KiCad board and
  README board sections. Its `[bring_up]` releases the hub's reset from RTC_OUT1 (PC13, held through a reset) and
  configures it over I2C2 with the `usb251xb` crate. The probe defaults to `1366:0101` (a J-Link on the receptacle's
  SBU pins). Matrix entry `g0portwright`.

  Upgrade notes: none for existing firmware; other presets' output is unchanged.

- Board preset `pico2` (TPL-63): the Raspberry Pi Pico 2 (RP2350A, 4 MB flash), `--board pico2`. Board map geometry
  comes from Raspberry Pi's public Pico (R3) Allegro file (no Pico 2 one is published; the board layout is the
  same), GP23/24/25/29 marked taken (SMPS mode, VBUS sense, LED, VSYS/3 ADC — the four GPIOs the datasheet says are
  internal). Matrix entry `rp2350pico2`.

- `client/tests/board_pins.rs.j2`'s generated test only matched STM32 pin names (TPL-63, found generating `pico2`):
  the pin-table parser only kept `` | `P `` rows and `firmware_points()` only split `NAME: CAPS`, missing RP's
  `` | `G `` rows and `NAME = PIN_n: CAPS` (the embassy field). Now the table parser keeps every `` | ` `` row and
  the points parser drops an `= EXPR` before the name. Upgrade notes: any `--board` firmware on RP with `--pins
  board` regenerate `<client>/tests/board_pins.rs` (byte for byte with a from-scratch `new`, confirmed on `pico2`);
  without a board preset this test isn't generated, nothing to do.

- A board preset on RP needs its own `[board] pin_nets` (TPL-63, found generating `pico2`): `bedrock_gen.py`'s
  `--pins board` already picks `^GP\d+$` by chip family, but `boardmap` (the Rust tool, `bedrock_board`) defaults
  `pin_nets` to STM32's `^P[A-K]\d+$` regardless of family, so an RP board's `docs/board/<preset>-pins.md` pin table
  came out with a header and no rows. `scripts/data/boards/pico2/pico2.toml` sets it explicitly; any future RP
  preset needs the same. No change to the generator; a preset-authoring note, not a code fix.

- `suite/py/src/lib.rs.j2`'s `blink()` wrapper (TPL-63, found generating `pico2`): always the multi-line
  `self.block(\n self.{{ B }}()?\n .blink(...),\n)` form, which is what `cargo fmt --check` wants only when the
  board accessor `{{ B }}` is long enough to not fit on one line (true for `cannify`, `nucleo_g0b1re`, false for the
  5-letter `pico2`, which rustfmt collapses). A length check now picks the single-line form `cargo fmt` would, same
  as `led_on` / `led_off` already did. Upgrade notes: `cargo fmt` fixes an existing firmware's `<py>/src/lib.rs` in
  place; a regenerate also picks it up.

- Board preset `b135b` (TPL-59): `--board b135b` generates firmware for the B135B FDCAN ISO USB (STM32H725IGK6
  TFBGA176+25, rev B): USB high speed through the USB3315 ULPI PHY (NXT on PC3), the 24 MHz HSE bypass clock tree
  (520 MHz at VOS0, PLL2 Q 80 MHz FDCAN, PLL3 Q 48 MHz USB), DirectSMPS, the RGB LED D201 lit low, SW201 on PE1,
  init pins for the PHY's reset, the HS / FS mux and the termination relay, `can[]` on FDCAN1 (PB9 / PB8, ADM3050E)
  and FDCAN3 (PG9 / PD12 on J203), ROM boot, `--pins board` (PA8, PB4, PE0), probe `1366:0101` (J-Link), the board
  map and README sections with ES0491's errata for the board. Matrix entry `h7b135b`. Upgrade notes: new preset,
  nothing changes for existing firmware.

- `--pins board` (MAP-11): a pad on KiCad's `unconnected-...` net (a BGA's spare balls) is no free pin, and a pin
  name with a second function (`PH0-OSC_IN`) counts as the pin. No change for the existing presets (nucleo_g0b1re,
  b129a_cannify). Upgrade notes: none; a firmware made from a BGA board's map regenerates `src/pins.rs` without the
  unconnected pins.

- `suite/py/src/lib.rs.j2`'s `blink()` wrapper (TPL-61, TPL-63): the one-line form is picked by rustfmt's
  `chain_width` (60) on `self.<accessor>()?.blink(...)`, not by the line's width; a firmware named `report`
  (accessor `connected`) got the one-line form and failed `cargo fmt --check`. Upgrade notes: `cargo fmt` fixes it.

- `[[buttons]]` on STM32 generates again (TPL-61): the RP2350-E9 list was a bool there; g0leds and g0canhw failed
  to generate. Upgrade notes: none.

- Python wrapper (TPL-61): the `Device`'s private accessor of the connected board is `connected()` whenever the
  firmware's name is one of `Device`'s methods (`report`, `log`, `counters`, `label`, ...), not only for `board`;
  a firmware named `report` failed to build its `_py` crate. Upgrade notes: nothing unless the firmware's name is
  one of those; then rename the accessor in `<name>_py/src/lib.rs` the same way.

- Board preset `report_b200a` (TPL-61): B200A rePort, RP2350B with 512 KiB flash, `--board report_b200a`; matrix
  entry `report`. `[[buttons]]`, `[[init]]` and `[bring_up]` now work on embassy-rp (TPL-18): pins named as
  the board map does (`GP22`), a pulled-down button on RP2350 read with the pad's input buffer on only for the read
  (RP2350-E9), `[bring_up]` right after `embassy_rp::init`. `[bring_up] what` (new, optional) is the line the
  generated FEATURES.md shows. Upgrade notes: nothing for existing firmware unless its preset gains these tables.

- Generated FEATURES.md and README (TPL-25, TPL-18): RP settings no longer claim "ECC-safe reads" (only G0 / H7
  have them); "Clock tree" is listed only when the preset's `[clock]` has code; new rows for `[bring_up]` and
  `buttons`. Upgrade notes: fix the two sentences by hand in a firmware's own FEATURES.md / README if it has them.

- `matrix` (TPL-46): entries that render `docs/board/` with this checkout's `boardmap` take turns; two at once
  relinked the binary under each other ("Text file busy", g0board's pins test failed). No change to generated output.

- Board preset `pico` (TPL-62): `--board pico` generates firmware for the Raspberry Pi Pico (R3), RP2040, 2 MiB
  W25Q16JVUXIQ: WireWeaver over the board's own USB, settings, counters, the host crates with the CLI `pico`,
  `pins` on every free GPIO of the two edges (GP0-22, GP26-28), variant from the bootrom silicon revision, boot and
  dfu through BOOTSEL, GP25 breathing on PWM slice 4 channel B, clock sync on embassy-rp's TIMER, the board map
  from Raspberry Pi's public Pico R3 design files and README board sections. The probe defaults to `2e8a:000c` (a
  Raspberry Pi Debug Probe), to be confirmed on hardware; there is no user button (BOOTSEL only) and no reset
  button (a power cycle). Matrix entry `pico`.

  Upgrade notes: none for existing firmware; no other preset's output is affected.

- `matrix` (TPL-46): a `--host` entry with a board preset renders `docs/board/` with this checkout's `boardmap`
  when none is on PATH, and reports a missing `boardmap` as a failed `board` step instead of crashing the run. No
  change to generated output.

- `--can` without a standby pin on G0 (TPL-68): `src/can.rs`'s `can_task` signature is on one line, as rustfmt
  keeps it (it was wrapped, failing `cargo fmt --check`). Upgrade notes: `cargo fmt` fixes it in place.

- CAN (TPL-53): `--can board|LIST|none` (default `none`) serves FDCAN channels as `can[]: ww_can_bus::Can` on
  embassy STM32G0 and H7 (needs `--wire-weaver`, `--log defmt`, `--counters`), ported from B135's firmware
  (`b135_fw/src/{can.rs,ww/can.rs}`, `b135_client/src/can.rs`).
  - `board` takes the preset's `[[can]]` tables (`instance`, `tx`, `rx`, `transceiver`, `standby`, `standby_active`
    `high|low`, H7 `fdcansel`); a list `FDCAN1:PD1,PB8,stby=PC13[:high|low],FDCAN3:PG9,PD12` works without a preset.
    Pins and instances are checked in stm32-data (TX / RX signals; the AF comes from embassy's pin traits). H7 takes
    two instances at most, each with half the message RAM (`bedrock_can::Controller::h7_half`; one instance gets
    `h7`, B135's layout); G0 has mcan's fixed RAM (3 / 3 / 3, no filter elements yet). CAN pins are left out of
    `--pins`. `--mcan-src git|PATH` [git] takes mcan from github.com/romixlab/mcan or a local checkout.
  - Firmware: `src/can.rs` (the CAN task on an `InterruptExecutor`, SWPMI1 / CEC / SPDIF_RX, whichever the chip has
    first; FDCAN interrupts one level below; RX and TX queues per channel, transmit credit, configure / filters /
    recover / abort commands, bus-off recovery, the transceiver's standby pin held inactive from boot; H7 runs the
    kernel clock off PLL2_Q at 80 MHz unless the preset's `fdcansel` names another, G0 off PCLK) and `src/ww/can.rs`
    (capabilities, configure, config, status, rx, tx, set_mode, recover, tx_abort, protocol_status, set_filters; the
    rest of `ww_can_bus::Can` is omitted). `firmware/Cargo.toml` gains `mcan` (`g0` / `h7`, `embassy`, `defmt`, no
    `rcc`), `bedrock_can` (from `--bedrock` like `bedrock_led`) and `ww_can_bus`; `src/ww.rs` the state, the
    `handler_model` entries and a `can_pump` arm in the server loop. Edge filtering stays off (ES0548 2.15.1 /
    ES0491 2.22.1), the Tx FIFO is used alone (2.15.2 / 2.22.2); ES0491 2.22.3 (DAR, `one_shot`) is not worked
    around (`references/errata.md`).
  - API crate: `ww_impl!(can[]: ww_can_bus::Can)` and the `ww_can_bus` dependency.
  - With `--host`: the client's `can` module (`Setup`, `CanRx`, `CanTx`, `can_*` methods, candump-style
    `frame_text`; host tests against `bedrock_can`), `<cli> can status|configure|send|dump [--index N]`, Python
    `can_configure`, `can_status`, `can_send`, `can_rx` and `examples/can_loopback.py`, and a README *CAN* section
    with an internal-loopback test (no bus, no transceiver).
  - Matrix: `g0can` (STM32G0B1CE, FDCAN1 PD1 / PB8, standby PC13) and `h7can` (STM32H725IG, FDCAN1 PB9 / PB8 and
    FDCAN3 PG9 / PD12).

  Upgrade notes: opt-in, nothing changes without `--can`. To add CAN to an existing firmware, regenerate it with its
  answers plus `--can ...` into a scratch directory and take `firmware/src/can.rs`, `firmware/src/ww/can.rs`, the
  `can` lines of `src/ww.rs`, `src/main.rs` (the clock mux, `can::start`) and `firmware/Cargo.toml`, the API's
  `can[]` (an additive API change: bump the API's minor version and `just api-save`) and, with `--host`, the client's
  `src/can.rs` and `src/can/`, the CLI's `can` command, the Python `can_*` functions and the README section. Check
  the transceiver's standby level against the schematic; nothing has run on hardware yet.

- The RP device suite, part 2 (TPL-57, TPL-50, TPL-48), for embassy on `--chip rp2040` / `rp2350` / `rp2350b`:
  - The LED breathes on RP PWM: `--led-mode auto` (the default) picks the LED pin's PWM slice and channel (slice
    `(n >> 1) & 7`, channel A on even GPIOs; slices 8-11 above GPIO 31 on RP2350B) and writes `src/led.rs` on
    embassy-rp's `Pwm` at about 2 kHz through `bedrock_led` mono, as on STM32: `led_task`, `led_on` / `led_off`,
    `led_at_boot`, and with `--wire-weaver` `leds: ww_indication::Indication`. `--led-mode gpio` keeps the plain
    output.
  - New option `--led-active high|low` [high]: `low` for an LED from 3V3 to the pin, the PWM output or the GPIO level
    inverted. RP only so far; it refuses elsewhere (TPL-67).
  - Clock sync on RP: `--clock-sync auto` turns `clock` on with `--wire-weaver` on embassy RP, as on STM32;
    `clock.info` names embassy-rp's `TIMER` (RP2040) / `TIMER0` (RP235x).
  - `--pins LIST` on RP: pins named `GP0`, `GP1`, ... (`GP2,GP3:ro`), `src/pins.rs` on embassy-rp's `Flex`, a pin
    disconnected (input buffer off, no pulls) until a host uses it; on RP2350 a pulled-down input keeps its input
    buffer off between reads (RP2350-E9). Board presets on RP default their pin nets to `GPn`.
  - Host docs: README "Pins" says "is" for a single left-out pin and drops "a panel per port" on RP; the `--pins`
    help names RP. Matrix: `rp2040pins`, `rp2350bled`, `rp2040gpio`, `rp2350clkoff`.
  - `new`'s hint no longer says `just api-save` needs `ww` (it doesn't since TPL-51).

  Upgrade notes: an embassy RP firmware regenerated with its answers now breathes and, with `--wire-weaver`, serves
  `leds` and `clock` (additive API items: a minor API version bump and `just api-save`); answer `--led-mode gpio`
  and / or `--clock-sync off` to keep it as it was. Otherwise regenerate into a scratch directory and take
  `src/led.rs`, `src/sync.rs`, `src/ww/leds.rs`, `src/ww/clock.rs`, the new parts of `src/ww.rs` and `src/main.rs`
  (the `led_task` spawn with its PWM slice), `Cargo.toml` (`bedrock_led`, `bedrock_sync`) and the API's `lib.rs`;
  with `--host` the client's `sync.rs` / `leds.rs`, the CLI, Python and README. A board whose LED goes from 3V3 to
  the pin adds `--led-active low`. `--pins` is new on RP: take `src/pins.rs` and its `ww.rs` / `main.rs` parts.
  Needs a board run: the breath, `leds identify`, `clock --watch` over USB, `just pins` and on RP2350 A2 a
  pulled-down pin reading low.

- The RP device suite, part 1 (TPL-25, TPL-55, TPL-56), for `--chip rp2040` / `rp2350` with `--wire-weaver` and
  without `--bootloader`:
  - Settings on RP flash: `--settings` writes `src/settings.rs` for embassy on RP (was region only): `ww_settings` on
    embassy-rp's blocking `Flash` through `BlockingAsync`, the region at the end of flash; main loads it and starts
    the LED at `led_at_boot`. An erase stalls XIP: embassy-rp runs it from RAM, core 0 only, core 1 paused.
  - `device.variant` on RP: `Variant { part, rev_id, rom_version, revision, package }` from SYSINFO CHIP_ID, the
    bootrom version byte and (RP2350) PACKAGE_SEL; `SiliconRevision` RP2040 B0..B2 / RP2350 A2..A4 by bootrom
    version, appendable as TPL-52; `Package` A (QFN-60) / B (QFN-80).
  - `device.boot` and `device.dfu.node` on RP (needs `--log defmt`): `reboot(Updater)` resets into BOOTSEL through
    the boot ROM (`src/boot.rs`), state always `Confirmed`, node `Profile::InPlace` from `bedrock_rom_boot::dfu`
    (the crate with no family feature). The USB serial number is `device.board`'s (the RP2350 ROM's in BOOTSEL).
  - With `--host`: client, CLI (`variant`, `boot`, `dfu`), Python and README for these items; texts name BOOTSEL
    instead of the STM32 ROM bootloader. Matrix: `rp2040h` gains `--settings`, new `rp2350h`.

  Upgrade notes: an RP `--wire-weaver` firmware gains API items (`variant`, `boot`, `dfu`; `settings` and `label`
  with `--settings`): additive, a minor API version bump and `just api-save`. Regenerate into a scratch directory and
  take `src/boot.rs`, `src/settings.rs`, the new parts of `src/ww/device.rs`, `src/ww.rs` (`serial_number`),
  `src/main.rs` (`boot::after_init`, the settings load), `Cargo.toml` (`bedrock_rom_boot`) and the API's `lib.rs`;
  with `--host` the client, CLI, Python module and README. Needs a board run: settings across a reset and power
  cut, `variant` on the board's silicon, `boot reboot --updater` then `ww dfu rp flash`.

- `--pins board`: the client's `tests/board_pins.rs` finds the pin table's Role column by its header and takes the
  pin from the first word of the Pin cell. It read column 5, which is Role only where boardmap adds the alias
  column (a Nucleo's Arduino names), and since MAP-10 the Pin cell also carries KiCad's pin name (`` `PA11` USB_N ``).
  Upgrade notes: firmware with `--pins board` takes the new `board_pins()` of `<name>_client/tests/board_pins.rs`;
  until then a board without aliases fails the test, and a re-rendered pin table with pin names may too.

- The `matrix` renders `docs/board/` (step `board`) before a `--host` entry's `cargo test` when `new` left it
  unrendered: `new` draws it only with a `boardmap` on PATH, and without the pin table the `--pins board` test
  `board_pins` fails (g0brd, g0board, g0cannify). It runs the `--bedrock` checkout's boardmap, else the one on PATH.
  Upgrade notes: none, generated output is unchanged.

- Board preset `b129a_cannify` (TPL-58): `--board b129a_cannify` generates firmware for the B129A CANnify Micro HV
  Pico-Lock (STM32G0B1CET6, LQFP48): WireWeaver over the board's own USB-C, settings, counters, backup counters, the
  host crates with the CLI `cannify`, `pins` on every free pin of J1 / J2, the 12 MHz HSE through the PLL to 64 MHz
  with the FDCAN kernel clock on the HSE, the LED D14 on PB14 breathing on TIM15, ROM boot over the same USB-C, the
  board map (top and bottom view, power tree, pin table) from the B129A KiCad board, and README board sections. The
  probe defaults to `0483:374b` (an ST-LINK/V2-1 on J2), to be confirmed on hardware. CAN itself is not in it yet.
  New preset keys: `[board] maker` (the template README's link text, "ST" for the Nucleo, was fixed) and
  `[readme] reset_how` (the README's "try it" for `led-at-boot` on a board without a reset button); a preset's
  README pieces take `{api}` (the API crate's name) besides `{cli}` and `{chip}`. Matrix entry `g0cannify`.

  Upgrade notes: none for existing firmware; the Nucleo's output is unchanged.

- The `matrix` runs `just api-save` before a `--host` `--wire-weaver` entry's `cargo test`: since TPL-51 the
  evolution test fails on a fresh project without the current version's snapshot, so every such entry failed
  `host-test` (g0brd, g0board and the rest) on a PC without `ww` on PATH — `new`'s `post_steps` already runs
  `ww api save` at generation time when `ww` is there, saving the snapshot before the matrix gets to it. `just
  api-save` only refreshes the same snapshot in that case, so the fix is harmless either way. Upgrade notes: none,
  generated output is unchanged.

- `sort_uses` orders two `use a::{...}` groups of one path by their items, as rustfmt does: they kept the order the
  templates emitted them in, so a preset's clock `use` beside the HSI48 one (`embassy_stm32::rcc::{Hse, ...}` and
  `embassy_stm32::rcc::{Hsi48Config, mux}`) failed `cargo fmt --check`. Upgrade notes: none (`cargo fmt` fixes it).

- USB high speed through an external ULPI PHY (TPL-54): `--usb-phy ulpi` (default `fs`, the on-chip full-speed PHY
  as before) serves WireWeaver over `USB_OTG_HS` at high speed on STM32 with embassy release: the 12 ULPI pins come
  from stm32-data, a board preset's `[usb] ulpi = { NXT = "PH4" }` picks a pin where there are several (the
  generator notes each choice), `src/ww.rs` gets `usb_driver()` with the ULPI pins and `usb::Driver::new_hs_ulpi`,
  512-byte bulk packets, a 1024-byte OUT buffer and `UsbTimings::hs_higher_speed()`; with `--pins` the ULPI pins are
  left out. A preset's `[clock] usb = true` means its clock snippet sets the USB kernel clock itself (e.g. PLL3Q
  48 MHz): the generator then adds no HSI48 / CRS lines. The `ww::usb_driver(...)` call in `main` is one argument
  per line when it gets long (only the ULPI one does). Upgrade notes: none for FS firmware (unchanged output); a
  board with a ULPI PHY regenerates with `--usb-phy ulpi` in a scratch directory and takes `usb_driver()`, the
  packet length and the timings in `src/ww.rs` and the `usb_driver` call in `src/main.rs`.

- Several LEDs and RGB LEDs from the board preset (TPL-18): a preset's `[[leds]]` list (`name`, `pin` or
  `rgb = [R, G, B]`, `active = "high" | "low"`, `role = status | heartbeat | activity | power | fault | user`)
  replaces `[answers] led`. Each pin gets a timer channel from stm32-data (no channel used twice, plain CHy before
  CHyN, general-purpose timers before advanced ones, the time driver on another timer); `src/led.rs` drives them all
  through `bedrock_led::Indication<N>` (SimplePwm split into channels, ComplementaryPwm for CHyN outputs, active low
  inverted), each LED showing its role's bedrock look at boot (`LOOKS`, index constants per LED, `set_led`,
  `set_colour` for RGB). `led_on` / `led_off` drive the first LED, `leds.NAMES` lists them all and `OnlyEssential`
  keeps the power and fault LEDs. `--board` also takes a directory with a `preset.toml` (the matrix's test presets in
  `scripts/data/matrix_presets/`). A single mono, active-high status LED generates exactly what `[answers] led` did.
  Upgrade notes: none for existing firmware; a board with several LEDs moves them into `[[leds]]` and takes
  `src/led.rs`, `src/ww/leds.rs` and the LED lines of `src/main.rs` from a scratch directory.

- More board hardware from the preset (TPL-18): `[[buttons]]` (`name`, `pin`, `pressed = "low" | "high"`,
  `pull = "none" | "up" | "down"`) become `Input`s served as read-only bool properties under `buttons` in the API
  (`src/ww/buttons.rs`, `true` while pressed); `[[init]]` (`pin`, `level`, `what`) are driven right after
  `embassy_stm32::init` and held for good; `[bring_up]` (`use`, `code`, `takes`, `[bring_up.dependencies]`) is board
  set-up code placed after them in `main` with its crates in the firmware's `Cargo.toml`; `[usb]` `product` and
  `manufacturer` name the USB device. With `--pins` every one of these pins is left out. Every pin of the preset is
  checked to be used once. `[usb]` `vid` / `pid` (both, 16-bit) set the device's USB id through
  `usb_init_with_ids` / `usb_init_with_endpoints_with_ids` and `UsbIds` (wire_weaver TR-17: a preset with them builds
  once that is in wire_weaver's master, or with `--ww-src` on a checkout that has it); the host crates' `USB_ID`, the
  CLI help and the README take the same id. Without them the output is as before, but for the comment above the
  `usb_init` closure in `src/ww.rs`, which said VID:PID could be set there (embassy-usb 0.6 doesn't allow it).
  Upgrade notes: none for existing firmware; a board that sets these up by hand can move them into its preset; one
  that needs its own VID:PID adds `[usb] vid` / `pid` and takes `start()` of `src/ww.rs` and `USB_ID` of the
  client from a scratch directory.

- `scripts/setup.py`: the module docstring is wrapped by the generator at 118 columns whatever the tool list is
  (it had lines of 122 and 134 on G0), and the four section rulers are 120 columns instead of 121. Upgrade notes:
  none needed, take the docstring from a scratch directory if you like.

- Silicon revisions that can grow (TPL-52): the API's `SiliconRevision` has `Unknown` first, then the errata sheet's
  revisions in its order, `ww_repr = unib32` (was `nib`) and the catch-all `Newer(u32)` (was `Other`), so a revision
  added to `stm32.toml` later is appended and an additive API change instead of renumbering `Unknown`.
  `stm32.toml` quotes each sheet's Applicability page, Table 2 "Device variants" (ES0548 Rev 4, ES0491 Rev 9, ES0392
  Rev 15, re-checked against the documents); ES0392's revision Y is marked "Y, W" as the sheet writes it. The matrix
  gains an `api-evolve` build (on `g0usb` and `h743`): one more revision at the end passes `ww api check`, one in
  front fails as breaking.

  Upgrade notes: a breaking change to the API for any firmware with `device.variant` (the discriminants move):
  regenerate into a scratch directory and take the `SiliconRevision` block of the API's `lib.rs`, bump the API's
  breaking version and `just api-save`. Host code that matched `Other` matches `Newer`, or `_`. Firmware code
  (`SiliconRevision::from_rev_id`) is unchanged. Take it together with the next breaking API change if there is one.

- API evolution check requires the current version's snapshot (TPL-51, wire_weaver EVO-12): `tests/evolution.rs`
  calls `wire_weaver_evolution::Check::require_current(true)` instead of `strict(true)`, so the test (and
  `just api-check`, CI, `.githooks/pre-commit`) fails until the version in the API crate's `Cargo.toml` has its own
  snapshot in `api_snapshots/` and the source matches it — the gap that let nucleo_g0b1re_template 0.1.5 ship API
  0.2.0 without `..._0_2_0.ron`. `just api-save` now saves (or refreshes) the current version's snapshot by running
  the same test with `WW_API_SAVE=1` (`cargo test -p <api> --test evolution --config "env.WW_API_SAVE.value='1'"`,
  works under the Windows `cmd.exe` shell too) instead of shelling out to `ww api save`, so saving needs no `ww`
  install. README "Changing the API", `AGENTS.md`, `scripts/rename.py` and the pre-commit hook's message updated
  to match. Upgrade notes: regenerate `<api>/tests/evolution.rs`, the root and `firmware/` `justfile`'s `api-save`
  recipe, `.githooks/pre-commit`'s message and README "Changing the API" from a scratch directory; run
  `just api-save` once to save the snapshot `require_current` now needs for the version already in `Cargo.toml`
  (a no-op if it was already saved) and commit `api_snapshots/` with it.

- `firmware/README.md`: the setup paragraph wraps at 116 columns (one line was 178 with probe-rs's installer), the
  memory table's backup-register row stays on one line with the boot word (it broke the table); the client's
  `tests/board_pins.rs` says to run `just board` when the rendered pin table is missing. Upgrade notes: none needed,
  take them if you like.

- Clock sync (TPL-40): `--clock-sync auto|on|off` (default `auto`: with `--wire-weaver` on embassy STM32), as
  nucleo_g0b1re_template's FW-11 / API-4 / HOST-6 / PY-3 (v0.1.7, a182dbc).
  - Firmware: `src/sync.rs` (the static `bedrock_sync::Sync`; over RTT it locks within 10 ms, over USB bedrock_sync's
    default 2 ms), `src/ww/clock.rs` (`ww_timebase::Clock` through `bedrock_sync::clock::ClockServer`, U32 µs, no
    sync line; `clock.info` names the time driver's timer), `mod sync` in `main.rs`, `clock` in `ServerState`,
    `clock.steer` in `handler_model` as async; with the LED breathing, `src/led.rs` runs `LEDS.run_with` on shared
    time. `firmware/Cargo.toml`: `bedrock_sync` (`embassy`, `ww-timebase`), `ww_timebase`, `ww_date_time`, `ww_si`'s
    `u32`; the `--ww-src` patch adds `ww_timebase` and `ww_si`.
  - API crate: `ww_impl!(clock: ww_timebase::Clock)`, `ww_timebase` dependency and features. Root workspace:
    `ww_timebase`, `ww_date_time`.
  - Host (`--host`): the client's `src/leds.rs` becomes `src/sync.rs` with `ClockCheck`, `clock_steering`,
    `wait_clock_locked`, `clock_check`, `clock_line` (and `ClockPhase` / `ClockStatus` re-exported); CLI `clock
    [--watch N] [--timeout S]`; Python `wait_clock_locked()`, `clock_check()`, `examples/clock.py`; README
    "LED and clock" (a preset's `readme-clock.md`: the measured residual on that board), FEATURES rows.
  - The G0 answers with `--board nucleo_g0b1re` regenerate all of G0's clock parts byte for byte.

  Upgrade notes: existing answers have no `clock_sync`, so they get `auto`: a `--wire-weaver` firmware on embassy
  STM32 gains `clock`. Regenerate into a scratch directory and take `src/sync.rs`, `src/ww/clock.rs` and the clock
  parts of `ww.rs`, `main.rs`, `led.rs`, both `Cargo.toml`s, the API's `lib.rs` and the host crates; or add
  `"clock_sync": "off"` to `bedrock_fw.json` to stay without it. `clock` is an addition to the API: bump its minor
  version, `#[since]` on the new item and `just api-save`. A firmware that took TPL-39's client `leds.rs` renames it
  to `sync.rs`. Check on the board: `<cli> clock --watch 30` locks within a few seconds.

- The LED breathes on its timer channel (TPL-39): `--led-mode auto|breath|gpio` (default `auto`: breath where the
  LED pin has a timer channel, embassy on STM32 so far), as nucleo_g0b1re_template's FW-10 / API-4 (v0.1.7, a182dbc).
  - The pin's `TIMx_CHy` (or `CHyN`) and AF come from stm32-data; `src/led.rs` drives it as `SimplePwm` (or
    `ComplementaryPwm`, duty inverted) at 1 kHz through embedded_bedrock's `bedrock_led` (`embassy` feature): a
    breath by default, `led_on` / `led_off` hold it solid on / off, `led_at_boot` starts it solid on. `main.rs`
    spawns `led::led_task` instead of keeping an `Output`.
  - embassy-stm32's time driver is named, `time-driver-timN` (TIM4, TIM3, ... minus the LED's timer), never
    `time-driver-any`, which may take the LED's timer.
  - With `--wire-weaver`: `leds: ww_indication::Indication` in the API (mode, brightness, identify), served by
    `src/ww/leds.rs`; `ww_indication` and `ww_si`'s `u32` feature in the firmware, `ww_indication` in the API crate
    and the root workspace, `ww_indication` in the `--ww-src` patch. With `--host`: client `src/leds.rs`
    (`leds_mode`, `set_leds_mode`, `brightness`, `set_brightness`, `identify`), CLI `leds show|mode|brightness|identify`,
    Python `leds_mode`, `brightness`, `identify()`, README "LED", FEATURES rows.
  - No timer channel on the pin, another framework, RP / nRF / ESP: the plain GPIO output as before (a note from
    `new`); `--led-mode breath` refuses there, `--led-mode gpio` keeps the old output everywhere.

  Upgrade notes: existing answers have no `led_mode`, so they get `auto`, and on STM32 embassy an LED pin with a
  timer channel now breathes. Regenerate into a scratch directory and compare `Cargo.toml` (the time driver: check
  nothing else in the firmware uses that timer; `bedrock_led`), `src/led.rs`, `src/main.rs` (the LED task replaces
  the `Output`), `src/ww.rs`, `src/ww/leds.rs` and the API crate; or add `"led_mode": "gpio"` to `bedrock_fw.json`
  to keep the plain output. `leds` is an addition to the API: bump its minor version, `#[since]` on the new item and
  `just api-save`. Host crates: `leds.rs` in the client and the CLI / Python additions. Check on the board: the LED
  breathes, `led on|off` hold it, `leds identify` blinks it.

- `--pins board|LIST|none` (TPL-46), default `none` (the `nucleo_g0b1re` preset answers `board`): the firmware serves
  `pins` (`ww_pin_diag::PinDiag`) beside the device suite, as nucleo_g0b1re_template FW-12 / TPL-11 (467f889) does.
  `board` takes every pin the preset's board map marks free, named as there, plus the preset's `[pins.read_only]`;
  a list `PA0,PB3,PC13:ro` works without a preset. Never the SWD pins, the LED or USB DP / DM. Embassy on STM32 with
  `--log defmt` (RP / nRF: TPL-48, the HAL crates: TPL-49).
  - Firmware: `src/pins.rs` (a pin stays analog until a host sets or reads it; `release_all` and every link drop put
    it back), the `PinDiag` impl in `src/ww.rs` (refusals counted with `cnt` when `--counters`, release on
    `LinkEvent::Down`), `Point` / `pins_points` in `src/ww/device.rs`, `mod pins` and `Pins::new` in `main.rs`,
    `ww_pin_diag` and `ww_gpio` in `firmware/Cargo.toml`.
  - API crate: `ww_impl!(pins: ww_pin_diag::PinDiag)`, `ww_pin_diag` / `ww_gpio` dependencies.
  - Host: `just pins` (`ww pins tui`: over RTT `--rtt CHIP --probe`, over USB `--api`, with the board map as preset
    when there is one), README "Pins" (from a preset also its `readme-pins.md`: the board's headers and a jumper
    test); with `--host` the root workspace and the client take `ww_pin_diag` / `ww_gpio`, a preset's pin test plan
    goes to `docs/board/`, and with a pin table `<name>_client/tests/board_pins.rs` checks the list against it.
  - The G0 answers with `--board nucleo_g0b1re` regenerate G0's `firmware/src`, `firmware/Cargo.toml`, the client
    test, the pin test plan and the README section byte for byte.

  Upgrade notes: new answer `pins` (missing = `none`, nothing changes). To add it: regenerate with `--pins` into a
  scratch directory and take `src/pins.rs` and the `pins` parts of `ww.rs`, `ww/device.rs`, `main.rs`, both
  `Cargo.toml`s, the API's `lib.rs`, the justfile and README; adding `pins` to the API is a minor version bump of
  the API crate (`just api-save` after it; `ww api save` 0.5.0 of 22 Oct panics on a `PinDiag` API, a newer `ww`
  is needed). Pins the firmware uses for something else must leave the list first. `just pins` needs a `ww` with
  `pins tui` (wire_weaver TOOL-21, ab32916). Run `ww pins test` on a board before relying on it.

- `--host`: the Python crate's lib has `test = false` (it is tested from Python with `just test-py`; `cargo test --workspace` no longer runs a Rust test binary that needs libpython at run time), and the CLI's `use` of the client wraps at rustfmt's 98 columns, not 100 (failed `rustfmt --check` for longer project names). Upgrade notes: add `test = false` under `[lib]` in `<name>_py/Cargo.toml`.
- Tested matrix: `f103m` builds release only (TPL-34).

- The template suite, host crates (TPL-37): `--host` generates `<name>_client`, `<name>_cli` and `<name>_py` next to
  the API crate, as nucleo_g0b1re_template (cc1c30b) has them.
  - `<name>_client`: the typed `<Board>` over the generated client with one `Error`, methods for the device items
    the answers have (firmware, last reset, board, uid, label, counters and the BKP buffer, log, variant,
    settings / LED at boot, boot, dfu, report). Target: with RTT `Probe` (chip, `<NAME>_PROBE` VID:PID from
    `--probe`, serial, ELF for a fast attach), with USB `Usb` (VID:PID `USB_ID`, serial). Counters and the log are
    decoded with the firmware's ELF, found by its build id (cnt_core).
  - `<name>_cli` (`--cli-name`): clap with anstream colour, dynamic completion (probe serials, or USB devices through
    nusb), `--version` with git SHA and build time (`build.rs`); `info`, `led`, the device subcommands, `probes` or
    `devices`.
  - `<name>_py`: PyO3 + maturin, a uv project (`uv lock` in `new`), `Device(...)`, examples `blink.py` and
    `device.py`, a pytest (`just test-py`).
  - Root `Cargo.toml` gains the members and `[workspace.dependencies]` for them; host crate versions in
    `versions.toml`. The G0 answers with `--board nucleo_g0b1re` regenerate G0's host crates but for wording and
    reflow (title "Nucleo-G0B1RE", the stm32.toml variant table with revisions Z and Y).

  Upgrade notes: existing firmware with `host` on and no host crates: regenerate into a scratch directory and copy
  `<name>_client/`, `<name>_cli/`, `<name>_py/` in, add them to the root workspace's members and dependencies, run
  `cargo generate-lockfile` and `uv lock` in `<name>_py/`. A firmware that already has its own host crates (G0)
  compares them and takes what it wants; nothing changes for firmware without `--host`. The client's methods need
  the device suite (TPL-41) in the API. Run `info`, `log -f` and `counters` once against the board.

- The device suite (TPL-41): every `--wire-weaver` firmware serves the device contract as nucleo_g0b1re_template
  does, with the items the answers allow.
  - API crate: `device: Device` with `firmware`, `last_reset` (crash capture), `board` (name, revision, serial from
    the preset or the project), `uid` (STM32 96-bit id; RP2040 the flash chip's id, RP2350 OTP chip id, nRF FICR
    DEVICEID), `label` and `settings` (`--settings`: `Settings` with `led_at_boot`), `counters` (`--counters`), `log`
    (`--log defmt`), `variant` (STM32 G0B1 / G0C1, H72x / H73x, H742 / H743 / H753 / H750: DBGMCU_IDCODE, FLASH_SIZE
    and a `SiliconRevision` table from the errata sheet), `boot` and `dfu` (below). Version 0.1.0 for new projects.
  - Firmware: `src/ww.rs` serves it (`ServerState::new` takes the last reset, the settings and on RP2040 the uid;
    a `select` over requests, the log pump and the settings write), `src/ww/device.rs` the `device` handlers,
    `src/log.rs` (`--log defmt`: `ww_defmt_logger` store, `device.log.frames` stream, and with RTT transport the
    defmt RTT tee that returns `ww_up` / `ww_down`), `src/settings.rs` gains `led_at_boot` (slot 1, the LED's state at
    boot) and `reset_to_defaults`. The log's ring and store are 4 / 8 KiB, 1 / 2 KiB on parts with less than 64 KiB
    of RAM.
  - `boot` and `dfu.node` through `bedrock_rom_boot` (G0, single-core H7; needs `--log defmt`, not with
    `--bootloader`): `src/boot.rs` (`boot::early()` first thing in `main`, the boot word in the last backup
    register, the boot-loop rescue), `memory.x` and `CNT_BKP_BUFFER_SIZE_WORDS` leave that word out of cnt's BKPSRAM.
    With `--ww-src` a local checkout, the `[patch]` also takes `ww_dfu` from it.
  - `ServerState::new` on one line when it fits (rustfmt).

  Upgrade notes: **breaking for the API** of existing `--wire-weaver` firmware with the flat layout (`firmware`,
  `last_reset`, `label` at the root of the API trait): they move under `device` (`device.firmware`, ...), so bump the
  API crate's version 0.1 -> 0.2, keep the 0.1 snapshot in `api_snapshots/` and run `just api-save`; host code that
  calls the old paths follows. Regenerate with the firmware's answers into a scratch directory and compare
  `<api>/src/lib.rs`, `src/ww.rs`, `src/ww/device.rs`, `src/log.rs`, `src/boot.rs`, `src/settings.rs`, `src/main.rs`,
  `memory.x` and `Cargo.toml`; take the `device` items the firmware wants, keep its own methods. Settings: the
  layout gains `led_at_boot` (slot 1): a firmware that already uses slot 1 picks another slot. ROM boot (G0 / H7
  without `--bootloader`): the boot word takes the last backup register, so cnt's BKP counters lose one word;
  test `dfu` and the boot-loop rescue on the board. A firmware made from nucleo_g0b1re_template (cc1c30b) with
  `--board nucleo_g0b1re` regenerates to its `firmware/src` byte for byte.

- The template suite, first part (TPL-37 layout, TPL-38, TPL-43, TPL-45): what nucleo_g0b1re_template proved, from
  the generator.
  - `--wire-weaver` projects get a host workspace at the root (`Cargo.toml` with the API crate as member, the
    firmware excluded, `Cargo.lock` from `cargo generate-lockfile` in `new`); the API crate loses its own
    `[workspace]`. Fixes the missing lockfile `#[ww_api_root]` needs with `--ww-src git` (TPL-43).
  - API evolution check (TPL-38): the API crate's dev-dependency `wire_weaver_evolution` and `tests/evolution.rs`
    (strict: the current version needs a snapshot in `api_snapshots/`), recipes `api-check`, `api-save`, `hooks`,
    `test`, `.githooks/pre-commit` and `scripts/hooks.py` (chained after the hooks already in `.git/hooks/`, never
    `core.hooksPath`), and a hooks step in `scripts/setup.py`.
  - `--probe VID:PID` (TPL-45): `.cargo/config.toml`'s runner (`probe-rs run --probe`, `cnt run --probe`) and every
    probe-rs / cnt recipe select the probe by it; the serial is appended from `<CLI>_PROBE` (environment or `.env`,
    `set dotenv-load`). Default: the board preset's, else the family's on-board probe (ST-LINK 0483:374b, RP's
    CMSIS-DAP 2e8a:000c, which replaces the udev needle `cmsis-dap` as the id; J-Link OB 1366:1015 on nRF).
  - `--board PRESET` (TPL-45): `scripts/data/boards/<preset>/`, answers plus the board's clock tree (replaces the
    clock TODO in `main.rs`), README board section, `docs/board/` and logo values. First preset `nucleo_g0b1re`.
  - `--host` (TPL-37, needs `--wire-weaver`): root `justfile` for the whole project, `.github/workflows/ci.yml` and
    `setup.yml` (actions/checkout@v5), `scripts/rename.py`, README, AGENTS (layout and procedures, then the upgrade
    section), FEATURES and CHANGELOG skeletons, LICENSE (MIT, holder vhrd.tech unless the preset names one), `docs/logo/` (Typst;
    `new` renders it when `typst` is on PATH) and `docs/board/` with `--board` (rendered when `boardmap` is on
    PATH). `--cli-name` names the CLI and the env prefix. The client, CLI and Python crates follow in the next
    entry.
  - embassy-stm32 `main.rs`: `let config` without `mut` when nothing changes it (an `unused_mut` warning failed
    `just lint`).

  Upgrade notes: existing `--wire-weaver` firmware: add the root `Cargo.toml` (regenerate and compare), drop the
  `[workspace]` table from `<api>/Cargo.toml`, move or create `Cargo.lock` at the root (`cargo generate-lockfile`),
  add `tests/evolution.rs` and the dev-dependency, run `just api-save` once to record the current API, then
  `just hooks`. Answer `probe` (new): the board's probe as `VID:PID`; take it into `.cargo/config.toml`'s runner
  and the recipes, and put the serial in `.env` (`<CLI>_PROBE=VID:PID:SERIAL`, not committed) on PCs with more than
  one probe. `host`, `board`, `cli_name` (new answers) default to off / none: say yes only when the firmware wants
  the host side or matches a preset; the files `--host` adds that a project already has (README, FEATURES,
  CHANGELOG, LICENSE) are its own: compare, never overwrite. A firmware made by hand from nucleo_g0b1re_template
  (`--board nucleo_g0b1re`) should regenerate to the same files apart from the host crates and the device suite,
  which arrive in later entries. Nothing on the target changes.

- Internal: the tested matrix of `references/frameworks.md#tested-matrix` is now data (`scripts/data/matrix.toml`)
  and a `matrix` subcommand that generates, builds, rustfmt-checks and flip-link-checks every entry (TPL-44). Each
  entry builds in its own cargo build dir under `~/.cache/bedrock_matrix/`, removed when the entry is done (a
  shared `build-dir` kept one per scratch path: two full runs filled a 555 GB disk). No generated output changed.

- `just setup` in every generated project (TPL-36): `scripts/setup.py` (run with uv, stdlib only) installs what the
  firmware needs on a fresh Arch, Ubuntu / Debian or Windows PC: rustup with the toolchain, targets and components of
  `rust-toolchain.toml` (Xtensa: espup), probe-rs, and as the answers need flip-link, espflash, cnt, ww. Steps that
  need root (system packages, the probe's udev rule, the ST-LINK driver on Windows) are printed, `--root` runs them;
  `--check` reports what is missing. It prints its plan first, naming every script it fetches and runs (rustup's and
  probe-rs's installers, probe-rs's udev rules from a pinned commit). The `justfile` is now generated for every
  target (ESP too), at the output root, with the `setup` recipe; with `--wire-weaver` its `flash-bootsel` (RP) and
  `cnt` recipes build with `cd firmware`, so they move from `firmware/justfile` to the root. The generated README's
  *Toolchain* section says `just setup`.

  Upgrade notes: take `scripts/setup.py` and the `setup` recipe as they are (no answers involved); a firmware with
  its own `justfile` adds the recipe. With `--wire-weaver`: move `firmware/justfile`'s recipes to the root
  `justfile` (they gain `cd firmware && `). Nothing on the target changes.

- `--build-info` builds with `--bedrock git` (BLD-8): embedded_bedrock now takes WireWeaver from git instead of
  `../wire_weaver`, so `bedrock_build` from git no longer fails with "no matching package named `wire_weaver`". With a
  local `--ww-src`, `Cargo.toml` and `bootloader/Cargo.toml` get a `[patch."https://github.com/vhrdtech/wire_weaver"]`
  block pointing bedrock_build's `wire_weaver`, `ww_date_time` and `ww_version` at that checkout. The bootloader's
  `build.rs` embeds `compact()` alone without its `defmt` feature (`bedrock_build::serialize_compact_build_info`),
  which failed to compile before. `bedrock_build` is on `build-info-common` 0.0.46, matching `build-info-build`
  (mismatched `BuildInfo` types before). New tested-matrix entries `g0bi` (local sources) and `g0bigit` (git
  sources, once per release).

  Upgrade notes: firmware with `"build_info": true` takes the new `bedrock_build` on `cargo update -p bedrock_build`
  (git) or at once (path). With a local `ww_src`, add the `[patch]` block (regenerate `Cargo.toml` and compare);
  without it the build has two WireWeavers, which works but builds twice. A bootloader with build info takes the
  `CARGO_FEATURE_DEFMT` branch in `build.rs`. Nothing to do for firmware without build info.

- `cnt run` as an alternative runner (TPL-35): `.cargo/config.toml` (every non-ESP family) carries a commented
  `runner = "cnt run --chip <CHIP>"` under the active `probe-rs run` one, and the generated `justfile` (now written
  for every non-ESP family, not just RP, TPL-27) gets a `cnt` recipe (`cargo build && cnt run`): both flash, reset
  and show the defmt log plus live counters as they change, without switching the default runner. `cnt` bumped to
  0.5 in `data/versions.toml` (macro API and on-target buffer format unchanged from 0.4).

  Upgrade notes: regenerate to pick up the commented runner line, the `justfile`'s `cnt` recipe and the `cnt` crate
  bump; an existing firmware can also add the line and recipe by hand. `cargo install cnt_cli` (0.5) on the host.

- `flash-bootsel`'s generated `justfile` recipe uses `ww dfu rp flash` (TPL-27): wire_weaver renamed `ww bootsel`
  under `ww dfu` (the old name still runs as a hidden alias for now). `references/frameworks.md` and the generated
  `ww/README.md.j2` updated to match.

  Upgrade notes: regenerate the `justfile` recipe, or edit it by hand (`ww bootsel` -> `ww dfu rp`); either name
  works until wire_weaver drops the alias.

- `--embassy release|main` (TPL-28), default `release`: `main` takes every embassy crate the project uses from
  embassy-rs/embassy main at the commit in `data/versions.toml` (`embassy-main`, 262fdba545 of 19 Oct 2026) through a
  `[patch.crates-io]` block in `Cargo.toml` and `bootloader/Cargo.toml`, the dependency lines staying the crates.io
  ones; the code then uses main's API (`mux::Usbsel::Hsi48`, `usb::Driver::new(usb, dp, dm, Irqs)`,
  `Driver::new_fs(usb, dp, dm, Irqs, buf, config)`). `release` prints the same block commented out, ready to switch.
  STM32 with `--framework embassy` only (RP / nRF / ESP: TPL-29). With `--wire-weaver` on a USB v1 / v4 part (F1, F3,
  L1, C0, G0, H5, U0, U3, U5) `src/ww.rs` calls `usb_init_with_endpoints` with double-buffered bulk endpoints
  (embassy-rs/embassy#7275, ~2x throughput behind a hub on Portwright); this needs WireWeaver with
  `usb_init_with_endpoints` (wire_weaver_usb_embassy, TR-12).

  Upgrade notes: new answer `embassy` (missing = `release`, nothing changes but the commented-out block at the end
  of `Cargo.toml`). A firmware already on embassy main by hand (Portwright: `[patch.crates-io]` on 262fdba, main's API
  in its own code) records `"embassy": "main"`; take the generated block only if its crate list or rev differs.

- G0 flash prefetch and the ES0548 check (TPL-32): with `--framework embassy` on STM32G0, `main.rs` turns
  `FLASH_ACR.PRFTEN` on after `embassy_stm32::init` (embassy-stm32 0.6 sets the wait states but leaves prefetch off,
  8-16% slower code at 64 MHz; embassy main does it itself). On dual-bank G0B1 / G0C1, `memory.x` gets
  `ASSERT(__etext <= 0x08040000, ...)`: ES0548 2.2.10, "the code prefetch may fail upon branching and function calls
  across flash memory banks", not fixed in any revision, so code reaching bank 2 now fails to link instead of
  HardFaulting at run time (seen on Portwright, its FW-38).

  Upgrade notes: G0 firmwares get the three `PRFTEN` lines in `main.rs` (embassy 0.6) or a comment (main), and on
  G0B1 / G0C1 the ASSERT in `memory.x`. A firmware whose code already spans both banks (Portwright: ~400 KiB) must keep
  prefetch off and leave the ASSERT out: reject both, note it in `nuances`. Check after taking it: the firmware
  links (the ASSERT holds), and runs.

- Errata (TPL-33): `new` prints where the chip's errata sheet is (STM32: the `errata_sheet` link of stm32-data plus
  http://www.efton.sk/STM32/gotcha/; RP, nRF, ESP: the vendor document), also in the generated `README.md` notes.
  `references/errata.md` lists them per vendor and the errata the template handles.

  Upgrade notes: README.md gains one note line; nothing else.

- `src/last_reset.rs` uses `Second::milli` (ww_si 0.2 removed `Second::milliseconds`), so `--wire-weaver` projects
  build against today's WireWeaver again.

  Upgrade notes: take the one-line change in `last_reset.rs` (firmware on ww_si 0.2 already has it, e.g. Portwright).

- `just flash-bootsel [SERIAL]` for RP targets (TPL-27): a generated `justfile` with one recipe — build release,
  then `ww bootsel flash` (wire_weaver CLT-21) writes the ELF straight through PICOBOOT in the RP2040/RP2350 boot
  ROM (BOOTSEL mode), no probe, picotool, elf2uf2 or objcopy step; `SERIAL` waits for the device to (re)appear and
  come back. Lands at the project root for a plain firmware, inside `firmware/` with `--wire-weaver`. probe-rs
  stays the default `cargo run`/`cargo build` runner. `references/frameworks.md`'s RP2040/RP235x alternative-runner
  line and both generated `README.md`s mention it.

  Upgrade notes: regenerating (or a template upgrade) adds `justfile` for existing RP firmwares; nothing else
  changes, no answer involved.

- Docs: product names written WireWeaver and ShrinkWrap in prose.

- Settings store (TPL-5): `--settings` replaces `--config-page`. The `SETTINGS` region (was `CONFIG`, one sector)
  is `--settings-pages` erase pages at the end of flash, which is the end of bank 2 on dual-bank parts so an erase
  doesn't stall code in bank 1; the default is enough pages for 8 KiB and at least 2 (`ww_settings` compacts into the
  next page before erasing one): 4 × 2 KiB on STM32G0B1, 2 × 128 KiB on F4 / H7 (with a note on the alternatives).
  For `--framework embassy` on STM32 G0 / H7 and parts without flash ECC (F0-F4, F7), without `--bootloader`, it also
  generates `src/settings.rs`: `DeviceSettings` (`#[derive(ww_settings::Settings)]`, one field `label`) and
  `SettingsStore` (`load` at boot, `set` + `persist_if_due` for writes once a change settles, `persist` for a write
  before answering, erase ahead after each write) on embassy-stm32's blocking `Flash`, read through
  `ww_ecc_flash::EccSafeFlash` on G0 / H7 so a word whose write a power cut interrupted reads as zeros instead of
  faulting every boot (G0: a `NonMaskableInt` handler in `main.rs` calls `ww_ecc_flash::on_nmi()` first), through
  embassy-embedded-hal's `BlockingAsync` elsewhere. `main` loads it after `embassy_stm32::init` and logs the label;
  without `--wire-weaver` the main loop calls `persist_if_due()`. With `--wire-weaver` the API root gets
  `ww_impl!(label: ww_user_info::UserInfo)` (name kept in flash, written before the call answers; `notes` omitted),
  `ServerState` gets `settings`, and the server task selects between the link and the settings' due time instead of
  `server.run()`. Other targets (RP, nRF, HAL frameworks, other ECC families, `--bootloader`) get the region only,
  with a warning naming TPL-24 / TPL-25 / TPL-26.

Upgrade notes: answer `config_page` is now `settings` (read as such from an old `bedrock_fw.json`, `check-answers`
prints `RENAMED`), new answer `settings_pages` (default 0 = automatic). The region moves and grows: `CONFIG` (the last
sector) becomes `SETTINGS` (the last N sectors), so `FLASH` shrinks (STM32G0B1 512K: `CONFIG` 2K at `0x0807_F800`,
`FLASH` 510K → `SETTINGS` 8K at `0x0807_E000`, `FLASH` 504K); check that the image still fits, and on dual-bank parts
that the code stays in bank 1 (below `BANK_2`) if erases must not stall it. Anything the firmware kept in `CONFIG`
by hand is not migrated: read it out before flashing, or keep its own region. In `memory.x` rename the region and
the `__config_start` / `__config_end` symbols to `SETTINGS` / `__settings_*`. Copy `src/settings.rs`, add `mod
settings;`, the `ww_settings` and `ww_ecc_flash` (G0 / H7, feature `stm32g0` / `stm32h7`) or `embassy-embedded-hal`
dependencies, the NMI handler on G0, and `SettingsStore::load(p.FLASH)` in `main`; a firmware that already owns
`FLASH` elsewhere passes it through. Needs WireWeaver with STD-32 (`ww_settings`) and SRV-19 (`mcu/ww_ecc_flash`,
2ed478f). With `--wire-weaver`: `ww_user_info` (and `ww_error`, `embassy-futures`) in the firmware, `ww_user_info` in
the API crate with its `std` / `defmt` features, the `label` line in the API trait (an API change: bump the API
crate's version), `LABEL_CAPABILITIES` in the `Consts` impl, the two `label_name` handlers, `"label.notes"` in
`omit`, and the server task's `select` loop (or call `persist_if_due()` from the firmware's own loop). A firmware
with its own settings API (Portwright `device.settings`, API-19) keeps its own fields in `DeviceSettings` at new slots.
`--ww-transport rtt` firmware (with or without settings) needs WireWeaver with TR-13: since TR-12 the RTT server
panicked on its first request. Test on hardware: set the label (`ww` over USB), cut the power, check it after the boot; and cut the power while a
write runs (a loop of label writes), the device still boots and has the old or the new label.

- `LastReset` reports the age of the crash (STD-27): `src/last_reset.rs` fills `ResetRecord::boots_since_crash` from
  `bedrock_crash` (`Crash::boots_since`, 0 = the last reset was the crash). **Upgrade notes**: needs the WireWeaver
  with STD-27 and `bedrock_crash` with record layout 2 (a record in RAM from the old layout is dropped, never
  misread); add `boots_since_crash: crash.map_or(0, |c| c.boots_since)` to the `ResetRecord` in `record()`.
- flip-link is really used (ROB-12): `linker = "flip-link"` in `.cargo/config.toml` for Cortex-M targets (application
  and bootloader) instead of `cargo:rustc-linker=flip-link` in `build.rs`, which is no build-script directive: Cargo
  ignored it and every generated firmware linked with plain rust-lld, stack above `.data` / `.bss`. The NOLOAD
  sections for extra RAM banks in `memory.x` no longer end with `. = ALIGN(n)`, so lld drops an empty one: flip-link
  0.1.12 counted the empty `.sram8` at the end of RP2350 RAM as used RAM and left a zero-size stack.

Upgrade notes: answer `no_flip_link` is unchanged. In `.cargo/config.toml` add `linker = "flip-link"` under
`[target.<triple>]` (also in `bootloader/.cargo/config.toml`), delete the `cargo:rustc-linker` line and its comment
from `build.rs`, and in `memory.x` drop `. = ALIGN(n);` from the extra-RAM sections (RP2350 `.sram8` / `.sram9`, STM32
banks). Changes the RAM layout of every firmware: check `_stack_start` equals the start of `.data` and `_stack_end`
the start of `RAM` (`readelf -s` / `-S`). Test on hardware: the firmware boots; a deliberate stack overflow (unbounded
recursion) ends in a HardFault (or a core lockup when the fault frame can't be stacked) instead of corrupting
`.data` / `.bss`. With crash capture the record may be missing after such an overflow when the core locked up.

- Crash capture, on by default on Cortex-M (ROB-11, PLAT-7 for every firmware; `--no-crash-capture` leaves it out).
  New dependency `bedrock_crash` (from `--bedrock`, like `--build-info`). The `HardFault` handler saves registers,
  fault status, 32 stack words and the uptime into a record in `.uninit` RAM and resets instead of looping; a new
  `#[panic_handler]` in `src/last_reset.rs` does the same for panics (replaces panic-probe / panic-rtt-target /
  panic-halt; with a debugger attached it still stops like panic-probe). `last_reset::boot()` in `main` reads the
  reset cause (STM32 `RCC_CSR` / `RCC_RSR` from stm32-data, any framework; RP `CHIP_RESET` + `WATCHDOG.REASON`;
  nRF / ESP not yet), counts boots and logs the last crash.
- GNU build id in every Cortex-M application: `--build-id=sha1` in `build.rs`, `.note.gnu.build-id` kept in flash by
  a `SECTIONS` block at the end of `memory.x` (symbols `__build_id_start` / `__build_id_end`).
- `--wire-weaver`: the API root gets `ww_impl!(firmware: ww_firmware_info::FirmwareInfo)` and, with crash capture,
  `ww_impl!(last_reset: ww_firmware_info::LastReset)`. `ww.rs` serves `FirmwareInfo` from `<Root>Consts` (API-36:
  `FIRMWARE_FIRMWARE = firmware_summary!()`, `firmware_build_id()` from flash, `BUILD_RECORD` omitted) and `LastReset`
  from the boot snapshot; `build.rs` calls `ww_firmware_info::build::emit()`. `ServerState` gets `last_reset`.

Upgrade notes: new option `crash_capture` (answer key `no_crash_capture`, default false = on). For an existing
Cortex-M firmware: add the `memory.x` build-id block and the `--build-id=sha1` line in `build.rs` (check with
`readelf -n`); add `bedrock_crash` to `Cargo.toml`, copy `src/last_reset.rs`, call `last_reset::boot()` right after
logging is set up, replace the HardFault body and drop the panic crate. Firmware with its own RAM init (usb_io_fw's
`init_ram.rs`) must leave cortex-m-rt's `.uninit` untouched, or give the record a region of its own. With
`--wire-weaver`: the API crate gets `ww_firmware_info`, two `ww_impl!` lines (an API change: bump the API crate's
version), the `Consts` impl and three `LastReset` handlers in `ww.rs`, `const_model` and `omit` in `ww_codegen!`.
Test on hardware: force a HardFault (e.g. a read from `0xFFFF_FFF0`) and a panic, check `last reset: Fault` /
`Panic` in the log after the reset and `LastReset` over WireWeaver, symbolize `pc` with the ELF.

- `--wire-weaver`: `src/ww.rs` builds against current WireWeaver master again (TPL-14): handlers take
  `_cx: &mut Context<'_, impl EventOut>`, `process_bytes` takes an `EventWriter` and the transport `Medium` (`()`).

Upgrade notes: firmware generated with 0.5.0 that hasn't adapted yet: change each handler's
`_msg_tx: &mut impl MessageSink` to `_cx: &mut Context<'_, impl EventOut>`, and `process_bytes` as in the new
`ww.rs` (`type Medium = ();`, `out: &mut EventWriter<'_, impl MessageSink>, medium: ()`, passed on to
`process_request_bytes(data, scratch, out, medium)`). Firmware that already adapted by hand (usb_io_fw,
portwright) has nothing to do.

## [0.5.0] - 2026-09-30

- `--wire-weaver`: WireWeaver device API. The output directory becomes a project root with a `#![no_std]` API crate
  (`--ww-api`, default `<name>_api`, blinky `led_on`/`led_off` trait) and the firmware in `firmware/`; `bedrock_fw.json`,
  `AGENTS.md`, `CLAUDE.md` and a project `README.md` stay at the root. `firmware/src/ww.rs` implements the API on
  `ServerState` (owns the LED) and runs the transport. Embassy on STM32 / RP / nRF only.
- `--ww-transport usb` (default, needs `--log defmt`): embassy-usb driver + `wire_weaver_usb_embassy`. STM32 USB
  peripheral, pins and interrupt come from stm32-data; HSI48 + CRS is set up as the 48 MHz USB clock when the part
  has both, otherwise a TODO. RP2040/RP235x and nRF52833/52840 (`usb = true` in `chips.toml`).
- `--ww-transport rtt`: `ww_device::rtt` on `rtt_init!` channels `ww_up`/`ww_down`; log output stays on up channel 0
  (defmt through `rtt-target` instead of `defmt-rtt`, or rprintln's terminal), works with `--log none` too.
- `--ww-src git|<path>`: WireWeaver crates from git (default) or a local checkout. `--bedrock <path>` is now relative
  to the output directory (the same as before without `--wire-weaver`).

Upgrade notes: new options `wire_weaver` (false), `ww_transport`, `ww_api`, `ww_src`; nothing changes for firmware
that does not use them. Adding WireWeaver to an existing firmware is a restructuring (firmware moves into `firmware/`),
do it only on request: generate a fresh project with the recorded answers + `--wire-weaver` and move the firmware's
code over, or keep the layout and copy `src/ww.rs`, the `Cargo.toml` WireWeaver section and the API crate by hand.
Test USB enumeration / RTT connection on hardware.

## [0.4.3] - 2026-09-30

- Generated `.rs` files pass `cargo fmt --check`: `use` items are sorted like rustfmt does (`sort_uses()` in the
  generator), the RP `#[embassy_executor::main(...)]` attribute and flash init are wrapped, the stm32-hal2 nested `use`
  is split into two lines.
- RP235x `memory.x`: `_stext` is 8-aligned (`ALIGN(..., 8)`), fixes the lld warning
  `address of section .text is not a multiple of alignment (8)`.
- `init_ram.rs`: the doc comment no longer says "generated from stm32-data" on RP/nRF; RP says the banks need no enable.
- `build.rs`: no unused `out` / `let _ = out;` on ESP without build info.

Upgrade notes: formatting only for `main.rs`/`build.rs` (running `cargo fmt` gives the same result). RP235x: change
`_stext` in `memory.x` to `ALIGN(ADDR(.start_block) + SIZEOF(.start_block), 8)`, check with `readelf -SW` that
`.text` follows `.start_block`, and boot once on hardware. `init_ram.rs`: comment only.

## [0.4.2] - 2026-09-30

- `build.rs`: `use` lines in rustfmt order, so `cargo fmt --check` passes on it.

Upgrade notes: if `build.rs` is untouched, replace it; otherwise swap `use std::path::PathBuf;` above `use std::{env, fs};`
(or just run `cargo fmt`). No functional change.

## [0.4.1] - 2026-09-30

- The backup-register region for `--bkp-counters` is named `BKPSRAM`, cnt's default `CNT_BKP_MEMORY_REGION`,
  so `.cargo/config.toml` no longer sets `CNT_BKP_MEMORY_REGION`. On chips that already have a real `BKPSRAM` RAM
  region (H7, H5, ... as listed by stm32-data) it stays `BKP_REGS` and the env var is still set.

Upgrade notes: only for `bkp_counters != "none"` on chips without a backup SRAM (e.g. G0, G4, L4). Rename `BKP_REGS` to
`BKPSRAM` in `memory.x` and drop `CNT_BKP_MEMORY_REGION` from `.cargo/config.toml`. Check with
`readelf -SW <elf> | grep cnt_bkp` that `.cnt_bkp_buffer` is still at the backup-register address.

## [0.4.0] - 2026-09-30

- `new` writes `bedrock_fw.json` (template repo/path/commit/version, all answers, upgrade history, rejected upgrades,
  firmware nuances) and `AGENTS.md` + `CLAUDE.md` describing the template upgrade procedure.
- `new --answers <bedrock_fw.json>` regenerates a project with the recorded answers; name and `--chip` become
  optional with it.
- New subcommands `check-answers` (options missing from / unknown to a firmware's answers) and `compare` (fuzzy,
  optionally 3-way comparison of a firmware with regenerated projects).

Upgrade notes: firmware generated before 0.4.0 has no `bedrock_fw.json`. Reconstruct the answers from the project
(`README.md` header, `Cargo.toml` features, `.cargo/config.toml`, `memory.x`), confirm them with the user, and find the
closest template commit by date (`git log --before=<project creation date>`); then follow the regular upgrade flow.
Take `AGENTS.md`, `CLAUDE.md`, `bedrock_fw.json` as new files.

## [0.3.0] - 2026-09-30

- `cnt` 0.4 (`4fb4c22`): `cnt!(name: u32)` counts unconditionally, `cnt_if!(cond, name: u32)`; BKP counters are placed
  by `cnt.x` into `BKP_REGS` via `CNT_BKP_MEMORY_REGION`; memory.x only declares the region. Generated code counts
  `led_toggles`/`loop_iterations`, `unhandled_exceptions`, with BKP counters `unhandled_exceptions_total`/`hard_faults`.

Upgrade notes: only for `counters: true`. Bump `cnt` in `Cargo.toml`, rewrite `cnt_if!(true, x: u32 += 1)` as
`cnt!(x: u32)`, add `CNT_BKP_MEMORY_REGION` to `.cargo/config.toml` and drop any hand-written `.cnt_bkp_buffer` section
from `memory.x`. Needs Rust 1.88+ and host `cnt_cli` 0.4 (rejects older firmware).

## [0.2.0] - 2026-09-28

- `--framework stm32xx-hal` (stm32-rs per-series HALs: F0/F1/F3/F4/F7/G0/G4/H7/L0/L4) (`1bd2751`).
- `--framework stm32-hal` renamed to `stm32-hal2` (`3cf6405`).
- Generator split into Jinja2 templates and TOML data tables, dependencies pinned via uv (`c23e644`).

Upgrade notes: answers with `framework: "stm32-hal"` must become `"stm32-hal2"` (same crate, same output).

## [0.1.0] - 2026-09-28

- First version of the skill (`01d6ae1`): STM32 / RP2040 / RP235x / nRF52 / nRF91 / ESP32 projects, embassy, stm32-hal
  or bare, defmt/RTT, embassy-boot bootloader, config page, cnt counters, backup-register counters, extra SRAM init,
  build info.
