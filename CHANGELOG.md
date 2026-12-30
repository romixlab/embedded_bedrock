# Changelog

Changes to the embedded_bedrock Rust crates (`bedrock_build`, `bedrock_build_info`, `bedrock_crash`, `bedrock_led`,
`bedrock_sync`, `bedrock_can`, `bedrock_usb`, `bedrock_rom_boot`, `bedrock_slot_store`, `bedrock_watchdog`, `bedrock_board`, `bedrock_lint`, `bedrock_clocks`, `bedrock_clocks_rt`, `bedrock`, `bedrock_cli`, `bedrock_usb_ch9`, `fw_registry`). The firmware template has its own changelog and version:
[firmware_template_skill/CHANGELOG.md](firmware_template_skill/CHANGELOG.md).

The format follows [Keep a Changelog](https://keepachangelog.com/), versions follow
[Semantic Versioning](https://semver.org/). Feature IDs refer to [FEATURES.md](FEATURES.md).

## [Unreleased]

## [0.16.0] - 2026-12-30

### Added

- `bedrock_crash::capture_fault_at`: the crash record names the stack that overflowed and has the real stack pointer. (ROB-23)
- `bedrock_crash::set_stacks`: a crash in firmware with a stack for interrupts and one for thread mode reads the right one. (ROB-22)

### Changed

- **Breaking:** takes `exact_units` 0.3 with wire_weaver 0.28.1, ww_stdlib 0.30.0 and their ww_base: move them together.

### Fixed

- `bedrock_crash`: a panic after an earlier crash records its own call chain, not the one of that crash. (ROB-21)

## [0.15.0] - 2026-12-23

### Changed

- **Breaking:** takes `exact_units` 0.2.0, with the wire_weaver, ww_base and ww_stdlib commits that use it: move them together.

## [0.14.0] - 2026-12-23

### Added

- `bedrock_sync` feature `bus-time`: `BusSync` gives a `Sync` to wire_weaver's `Server::with_time`, for a CAN bus's shared time (DEV-21).
- `SharedClock::line_at` and `coasts_us`: the line it slews to, and how long it has had no point. (DEV-21)

### Changed

- **Breaking:** `bedrock_sync::Source` has `Bus`, ranked after a line and before the host. (DEV-21)
- **Breaking:** `bedrock_sync::Steer` has `carried`: the host goes before a bus time that a node only carries on. (DEV-21)
- **Breaking:** Crates build against wire_weaver 0.18 and ww_stdlib 0.19; firmware moves its pins with them (USBD-5).

## [0.13.1] - 2026-12-23

### Added

- `bedrock_usb` feature `acm`: CDC-ACM serial port with line coding, DTR, break and serial state (USBD-18).

## [0.13.0] - 2026-12-23

### Changed

- Crates build against wire_weaver 0.16 and ww_stdlib 0.17; firmware moves its pins with them (USBD-5).

## [0.12.1] - 2026-12-22

### Added

- `bedrock_usb` feature `ncm`: CDC-NCM network interface with an embassy-net driver and static buffers; example `g0b1_ncm` (USBD-16).

## [0.12.0] - 2026-12-18

### Changed

- Crates build against wire_weaver 0.10 and ww_stdlib 1102350a (snapshot fixes); firmware moves its pins with them.

## [0.11.0] - 2026-12-18

### Changed

- Crates build against wire_weaver 0.9.1 and ww_stdlib 0.10 (`ww_dfu`, `ww_can_bus` 0.2); firmware moves its pins with them.

## [0.10.0] - 2026-12-15

### Added

- `bedrock_crash`: counts consecutive abnormal and watchdog resets; `RescuePolicy` says when to enter the ROM bootloader (ROB-16).
- `bedrock_watchdog`: hardware watchdog fed only while every work loop beats its heartbeat; RP2350 driver (ROB-17).
- `bedrock_rom_boot` feature `rp235x`: RP2350 BOOTSEL reboots and the boot-loop rescue, following errata E19 and E30 (ROB-18).
- `bedrock_rom_boot` feature `rp235x`: reads matrix keys with plain GPIO before the clocks, timed by TIMER0 ticks and with the counts for a log (`keys_lows`), and reboots into BOOTSEL when one is held (ROB-19).
- `bedrock_rom_boot`: RP2350 A/B partition table and try before you buy: the trial state, the buy and its deadline, reads outside the partition (ROB-20).
- `bedrock_rom_boot` feature `rp235x`: a BOOTSEL reboot says why (asked, rescue, key) in the ROM's record of the last reboot (ROB-18).

### Changed

- `bedrock_crash`: record layout v3, 384 bytes; a record of an older layout reads as lost once (ROB-16).

## [0.9.0] - 2026-12-14

### Added

- `bedrock_slot_store`: one large document (a keymap, a calibration table) in two flash slots, whole after a power cut (ROB-15).

## [0.8.0] - 2026-12-13

### Added

- `bedrock_led` feature `strip`: rainbow, wave, reactive ripple and colour breath for pixel strips, pure functions of shared time (DEV-20).

## [0.7.0] - 2026-12-12

### Fixed

- `bedrock_sync` and `bedrock_can` build against wire_weaver's typed details (CLT-93): a common error's `reason` is a `Detail::text`. `bedrock_build_info`'s `BuildInfo` trait declares its effect (`read`), which wire_weaver now requires.

### Changed

- `bedrock_crash` builds the 376-byte record in place instead of copying it: `boot` needs one record on the stack instead of three (1608 to 816 bytes in a G0 firmware's boot), `capture_fault` and `capture_panic` one instead of two (fault path 870 to about 460 bytes); flash 216 bytes smaller on thumbv6m. New `Record::reset` empties a record in place (ROB-11).

- Checks book, lint messages and the B153A preset name the repo `portwright` where a finding was seen (was `typec_dongle`, renamed).

## [0.6.1] - 2026-11-20

### Changed

- Tests follow the product rename Donguru to Portwright: `bedrock_usb` golden device (`tests/portwright.rs`, new USB strings), `bedrock_clocks` golden plan (USBD-1, RCC-14).

## [0.6.0] - 2026-11-17

### Changed

- **Breaking:** WireWeaver crates come from their new repositories: wire_weaver, ww_base and ww_stdlib; `just ww-bump` moves them (BLD-10).
- **Breaking:** `bedrock_can` answers `ww_api::Error<CanError>`: common errors leave `CanError` as in ww_can_bus.
- **Breaking:** `bedrock_sync::clock::ClockServer` answers `CommonError` where it answered `ClockError`, as ww_timebase's `Clock` does now.
- `bedrock_build`, `bedrock_build_info`, `bedrock_can`, `bedrock_sync`, `bedrock_rom_boot`, `bedrock` take `ww_api`, not the `wire_weaver` runtime.

## [0.5.0] - 2026-11-14

### Changed

- **Breaking:** `bedrock_sync::clock::ClockServer::shared_now` returns `UnixMicros<u64>`, the type of wire_weaver's typed `Clock::shared_now`.

## [0.4.1] - 2026-11-14

### Added

- `bedrock_clocks::g0`: exact clock planning for the STM32G0B1 / G0C1 (RM0444 Rev 5, DS13560 Rev 6, ES0548 Rev 4), on the H72x pattern (RCC-14). Part number decoding (flash size, so dual-bank), Range 1 / Range 2, HSE crystal or bypass, HSI16 with HSIDIV, HSI48 with the CRS on the USB SOF, the PLL (PLLM / PLLN / PLLP / PLLQ / PLLR as bounded knob types refused in exact_units' `OutOfRange` words), SYSCLK / HCLK / PCLK / TIMPCLK, every RCC_CCIPR / CCIPR2 kernel mux, peripherals in use and targets. Checks name the key, the exact value, the range and the document: PLL input, VCO, P / Q / R per range, SYSCLK per range, HCLK and PCLK, flash wait states from RM0444 Table 12, HSE and HSI48 per range, ADC kernel clock and fADC, USB exactly 48 MHz with PCLK of at least 12 MHz, USB on HSI48 only with the CRS, UCPD needs HSI16, prefetch refused on a dual-bank part (ES0548 2.2.10) unless allowed by name, HSIDIV not ÷1 warned (ES0548 2.2.4). The CRS RELOAD and FELIM are worked out from RM0444 §6.4.3-6.4.4 (FELIM rounded up once). `g0::emit` writes `clocks.rs` for `bedrock_clocks_rt::g0`; golden test with Donguru's tree (`tests/donguru.rs`, `tests/golden/donguru_clocks.rs`).
- `bedrock_clocks_rt::g0`: `apply(&Plan)` in RM0444's order (back to HSISYS when a PLL runs, Range 1 before the clocks go up and Range 2 after they come down, HSEBYP only with HSE off since it survives every reset but power-on, PLL configured while off, wait states up before the switch and down after it, kernel muxes, CRS_CFGR before CRS_CR turns the counter on, HSI16 off when unused), every wait bounded and named; `verify(&Plan)` names the first register that differs. Host tests on a simulated chip with Donguru's golden plan (RCC-15).
- `bedrock_clocks_rt::g0`: `Plan::checks()` as a `const fn` and `verify_checks(&[Check])`, so firmware keeps the read-back table in a `static` instead of building 160 bytes of it on the stack at boot (172 bytes less code on Donguru at opt-level z, 176 more at 3, RCC-16).
- `bedrock_clocks_rt` feature `q`: exact_units' `q!` and `assert_in!` through the re-export, so firmware checks the plan's consts against its own assumptions at compile time.

### Changed

- `bedrock_clocks`: the H72x family is behind the default feature `h72x` (it alone needs stm32-metapac's H725). `Finding`, `Severity`, `KnobError` and `Overflow` live at the crate root for both families, re-exported where they were; the H72x output is unchanged (B135's golden file is byte for byte the same).
- `bedrock_clocks_rt`: `Regs` and `Mmio` live at the crate root for both families, re-exported from `h72x`.

## [0.4.0] - 2026-11-14

### Removed

- **Breaking:** `bedrock-board check` and the model's checks: run `spl check` (spirit_level's `brd-*` lints) instead (BOARD-2).
- **Breaking:** `bedrock_board_model` moved to spirit_level as `sl_board_model`; the schema stays the same (BOARD-1).

## [0.3.1] - 2026-11-14

### Added

- `bedrock_board_model`: the `board.toml` schema, loading with spans, revisions and reworks as patches (BOARD-1).
- `bedrock-board check`: pins, chip signals (stm32-data) and PCB nets on every revision and rework, text or JSON (BOARD-2).
- B135's board description for both revisions, clean against both PCBs in the tests (BOARD-3).

### Fixed

- `boardmap --version` shows the commit's time instead of the build clock, also in a worktree (MAP-9).

## [0.3.0] - 2026-11-13

### Added

- `bedrock_can::bit_rate(clock_hz, &BitTiming)`: the bit rate on plain integers, as `BitTiming::bit_rate` was before STD-114, so firmware logs it without converting a `Hertz` (DEV-19).

### Changed

- **Breaking:** `bedrock_can` takes its CAN FD lengths from exact_units NUM-31: `FrameLen` is `Fixed<Byte, One, u8, OneOf<CanFdLengths>>`, a length a DLC can say (0..=8, 12, 16, 20, 24, 32, 48, 64); `fd_len` returns `Option<FrameLen>` (`try_new_rounded(len, Rounding::Ceil)`), and `TxPlan::len` is a `FrameLen` (`.get()` for the byte count). The local `FD_LENGTHS` table is gone. Lengths are unchanged: tests pin every length 0..=300 and every frame kind (DEV-17).
- **Breaking:** `bedrock_can` follows wire_weaver STD-114 (`ww_can_bus` typed numbers, wire `w2.0`): `NOMINAL` and `DATA` hold their limits as `Fixed` time quanta and prescalers, `rate_segments` and `check_segments` read and build `BitTiming` with typed segments, `capabilities` reports its FIFOs, queues and filters as counted `Fixed`s, and an invalid argument names its position as an `Index`. Behaviour is unchanged: the tests pin every length and every frame kind (DEV-19).
- `bedrock_clocks` reads exact_units' fallible `numer()` / `denom()` (a value that does not fit u128 is refused) when it writes `clocks.rs`; the output is unchanged (RCC-1).
- Cargo.lock takes wire_weaver 98913ad (STD-114) and exact_units f81c1a7, which moved together (DEV-19).
- Cargo.lock takes exact_units 2de6095: a `OneOf` value to its code is one search or none (P2401#13nov-0127), so the CAN FD length path costs no more than the hand-written table did (DEV-17).
- Cargo.lock takes exact_units a413902: `Prefix::ratio_to`'s SI path is table loads out of line (P2401#13nov-0152), which takes back the 414 B integer scaling grew on Cortex-M from e362e57 to f81c1a7. The template's h7can firmware (release, thumbv7em) is 140,560 B of .text + .rodata, 48 B over its size before STD-114: wire_weaver brings its EVO-58 time-of-day bounds (+96 B), EVO-65 `NodeInfo` serializer (+56 B) and 88 B of constants, and the scaling and CAN paths are smaller than before (DEV-19).
- `bedrock_sync` with `ww-timebase` follows wire_weaver EVO-58 (`ww_timebase` on wire `w2.0`): it reads a `SteerPoint`'s typed `shared` (`UnixMicros`), `rate` (`Ppb`) and `error` (`Micros`) and a steerer's `InstanceId`, and reports `SyncStatus::slew` as `Micros<i32>`. The clock itself still runs on plain µs, and its behaviour is unchanged (DEV-13).
- `bedrock_rom_boot` with `ww-dfu` follows wire_weaver EVO-65 (`ww_dfu` on wire `w2.0`): `dfu::node` answers `app: None` (no image descriptor), `security_floor` 0 and `geometry` 0, and the last result has no version. These are the same facts as before in the new shape (DEV-16).

## [0.2.63] - 2026-11-10

### Changed

- `bedrock_clocks`: a divider out of its RM0468 field range is refused in exact_units' `OutOfRange` words after the knob's, `m: DIVM ÷0 is out of 1..=63 (Ratio, u8) [RM0468 Rev 3 §8.7.10 p.377]`; the planner's own range-message helper is gone (RCC-1).
- Cargo.lock takes exact_units e362e57 (`Fixed::try_new` refuses with `OutOfRange`) and wire_weaver 8c3c64c, which moved together: exact_units takes shrink_wrap from wire_weaver (RCC-1).

## [0.2.62] - 2026-11-09

### Fixed

- `firmware_template_skill` 0.2.62: firmware_template_skill/CHANGELOG.md, section [Unreleased]

## [0.2.61] - 2026-11-09

### Added

- `bedrock_usb` feature `ww`, the WireWeaver class (USBD-5): `ww_function!` writes the function's descriptors as `wire_weaver_usb_embassy` does (vendor class, the framing as interface protocol, the API id as interface string, a bulk OUT and a bulk IN endpoint, the vendor descriptors 0x40-0x42 with the constants from `ww_link`, WinUSB and the device interface GUID through MS OS 2.0 at device and function level), and a test holds the Donguru device built with it to the hand-written one that equals embassy-usb's `Builder`. `ww::Sender` and `ww::Receiver` are `ww_device::PacketSink` / `PacketSource` on the typed bulk endpoints (single or double buffered), the sender with a write timeout (a `ww::Sleep`, feature `embassy-time` for `embassy_time::Duration`). Descriptor 0x40 names this stack `bdus` and its version where embassy's says `wwue`. **Needs** wire_weaver's TR-23 (`ww_link` USB constants): until it is on wire_weaver's main, build with `just dev-local` against its branch, and `Cargo.lock` takes `ww_device` / `ww_link` with the next `cargo update -p wire_weaver`.

## [0.2.60] - 2026-11-08

### Added

- `bedrock_usb::v1`, the usb_v4 driver on the usb_v1 and usb_v2 peripherals, the ones without `USB_BCDR` (STM32F1, F3, L1): `v1::Mmio<A>` with the USB SRAM's spacing as a type (`Spaced512` for "1 x 16 bits / word" on F102 / F103, F303xB/C and L1, `Packed512` for the F373, `Packed1024` for the F303xD/E), and `v1::PullUp` for what connects DP (a fixed resistor, a GPIO, or the L1's SYSCFG_PMC USB_PU). Driver, endpoints, `Usb` and layout are shared with usb_v4 and usb_v3. Feature `embassy-stm32`: `v1::embassy::new` and `gpio_pull_up`, plus feature `stm32f1` on the F1; `v1::on_interrupt::<A>()` for bare firmware, reading the registration in place as usb_v4's does. SOF timestamps (`State::with_sof`, `v1::Sof`) work as on usb_v4. The 800 ns wait before an OUT read stays: ES0125 and ES0241 list the erratum on the L1 (USBD-11).
- `bedrock_usb::v3::Family::F0` and `L0`: stm32-metapac has the F04x / F07x and L0 USB on usb_v3, with BCDR, so they run on `v3` (USBD-11).
- `bedrock_usb/examples/f103_loopback`: the loopback device on a blue pill (STM32F103, usb_v1). `just lint` builds it at opt-level z and 3, `just usb-size` measures it: bedrock_usb is 8286 bytes at z and 9616 at 3 there (USBD-11).

### Changed

- `bedrock_usb::v4::Regs`: `set_pull_up(on)` replaces `bcdr()` / `set_bcdr()`, so a peripheral without `USB_BCDR` says how it connects DP; the usb_v4 and usb_v3 `Mmio` keep the DPPU read-modify-write (`v4::regs::set_dppu`) (USBD-11).

## [0.2.59] - 2026-11-08

### Added

- `bedrock_usb::v3`, the usb_v4 driver on the usb_v3 peripheral with 16-bit USB SRAM (STM32L4, G4, WB): `v3::Mmio` makes each SRAM word two half-word accesses (RM0440: "Word (32-bit) accesses are not allowed") and writes only the low 16 bits of each register; the buffer table is usb_v4's byte for byte, `USB_BTABLE` is set to 0. The driver, endpoints, `Usb` and the layout are shared. `Driver::new` fails the build when a device's buffers don't fit the peripheral's USB SRAM (1024 bytes on usb_v3, `Regs::SRAM_SIZE`). Feature `embassy-stm32`: `v3::embassy::new` validates VDDUSB on the L4 and WB (PWR_CR2 USV) and puts DP / DM on their alternate function where the chip has one; bind `USB_LP` (G4, WB) or `USB` (L4); `v3::on_interrupt()` for bare firmware. SOF timestamps (`State::with_sof`, `v3::Sof`) work as on usb_v4. The 800 ns wait before an OUT read stays: ES0387 2.22.4 lists the G0B1's erratum on the L45x too (USBD-9).
- `bedrock_usb/examples/g474_loopback`: the G0B1 example's device on the STM32G474 (usb_v3, SYSCLK 170 MHz, USB from HSI48 with CRS). `just lint` builds it at opt-level z and 3, `just usb-size` measures it: bedrock_usb is 8230 bytes at z and 8962 at 3 there (USBD-9).

## [0.2.58] - 2026-11-08

### Added

- `bedrock_usb::otg`, the driver for the Synopsys OTG core in device mode (STM32H72x / H73x USB1 OTG_HS first, over ULPI with a high-speed PHY or on the embedded full-speed PHY), slave mode without DMA: registers held to embassy-usb-synopsys-otg's `otg_v1`, the FIFO RAM and OUT buffers laid out from the device at compile time and checked against the core, start-up, an interrupt handler that handles the bus reset and empties the receive FIFO, `Ep0`, typed `BulkOut` / `BulkIn` (single- or double-buffered) and `InterruptIn`, enable and halt with DATA0, OUT endpoints disabled under the global OUT NAK. `descriptors!(Desc = DEVICE, otg = Core::H7_OTG_HS)` and `otg_state!` declare a device on it. Feature `sim`: the simulated core its host tests run on, at full and high speed. Feature `embassy-stm32-otg`: `otg::embassy::new_ulpi` / `new_fs` on `Peri<USB_OTG_HS>` with the pins, the USB supply and the ULPI clock (USBD-8).
- High-speed descriptors: `Device::high_speed`, 512-byte bulk endpoints and the microframe interrupt interval at high speed, `CONFIG_DESC_HS`, `DEVICE_QUALIFIER` and OTHER_SPEED_CONFIGURATION, served by the speed the device enumerated at (USBD-8).
- `bedrock_usb/examples/h725_loopback`: example firmware for the STM32H725 (OTG_HS over ULPI), a high-speed vendor bulk loopback; `just lint` builds it, `just usb-size` measures it (USBD-8).

### Changed

- `bedrock_usb::Usb` runs over a `Backend` trait (usb_v4 or OTG driver) and EP0 over `ControlEndpoint`; `Ep0Error` moved to the crate root (USBD-8).
- The OTG driver's interrupt registration is read in place, without a copy per interrupt, as the usb_v4 driver's; a second registration panics (USBD-8).

## [0.2.57] - 2026-11-08

### Added

- `bedrock_usb` SOF timestamps: a state made with `State::with_sof(now_us)` (`state!(static USB_STATE: Desc, sof = now_us)`) unmasks SOF and ESOF, and the interrupt handler reads the firmware's local clock first thing on every SOF and keeps it with FNR's frame number, a SOF count, the missed SOFs (ESOFs while FNR's LCK is set) and LCK itself (`State::sof()`, `Driver::sof()`, `v4::Sof`). ESOF is masked while the bus is suspended. Off by default: 1000 interrupts a second (USBD-10).
- `bedrock_sync::sof` (feature `sof`): `SofTrack` measures the local clock against USB frames from those timestamps: the 11-bit frame number unwrapped by the local time, the earliest sample of each 128-frame window as a point, the rate fitted over up to 65 s, starting over after a gap, a jump to another host or a run of late samples. `local_at(frame)` gives the local time of a recent frame, `map()` what a device tells its host, `steer()` turns a host point referenced to a frame into a `Steer`. The module docs say what frames mean for the host side (wire_weaver's `ww_clock_sync`) (USBD-10).
- `bedrock_usb/examples/g0b1_loopback` feature `sof`: SOFs stamped with embassy-time and fitted by a `SofTrack` task; `just lint` builds it, `just usb-size` measures it (USBD-10).

### Changed

- `bedrock_usb::v4::on_interrupt()` reads the registered driver in place instead of copying it out of a `Mutex<Cell>` twice through `memcpy`: an interrupt on the shared G0 vector with no USB flag pending takes 56 cycles instead of 282 at opt-level z, and the handler's frame is 104 B instead of 144 B. A second `Driver::register()` panics (USBD-10).

## [0.2.56] - 2026-11-08

### Added

- `bedrock_usb::Usb`, the device: `run()` serves bus events and EP0 in one future, as embassy-usb's `UsbDevice::run()`, joining the control machine to the usb_v4 driver (whole control transfers packet by packet, the address after SET_ADDRESS's status stage, endpoints enabled with DATA0 on SET_CONFIGURATION and SET_INTERFACE, halts, suspend and resume to the handlers). The bus status for the rest of the firmware (`State::status()`, `status_changed()`): configured, suspended, configured once, bus resets and bus resets while configured, which tell a hub bouncing the port from a host that deconfigures (USBD-4).
- `bedrock_usb/examples/g0b1_loopback`: example firmware for the STM32G0B1 (embassy, USB from HSI48 with CRS), a vendor bulk loopback on double-buffered endpoints with WinUSB through MS OS 2.0 and the serial from the UID. `just lint` builds it at opt-level z and 3; `just usb-size` lists its code per crate and per bedrock_usb file (USBD-4).
- `bedrock-lint code-size <ELF>`: code bytes per source file or `--by-crate` from the DWARF line table, so code LTO inlined across crates counts where it was written (LINT-12).
- `bedrock_usb::v4`, the driver for the usb_v4 peripheral with 32-bit USB SRAM (G0B1 first): CHEPnR writes with invariant and toggle values, USB SRAM word copies, start-up, an interrupt handler that handles the bus reset itself, `Ep0` for the control state machine, typed `BulkOut` / `BulkIn` (single- or double-buffered) and `InterruptIn` checked against the descriptors at compile time, enable and halt with DATA0, the ES0548 2.16.1 wait before every OUT read. `state!` declares the shared state sized by the layout. Feature `embassy-stm32`: the interrupt handler for `bind_interrupts!` (shares the G0's `USB_UCPD1_2` with UCPD) and `embassy::new` on `Peri<USB>`; `v4::on_interrupt()` for bare firmware. Feature `sim`: the simulated peripheral the host tests run on (USBD-3).

### Fixed

- `bedrock_usb::v4::Mmio`'s short waits (tSTARTUP, the ES0548 2.16.1 wait before every OUT read) count cycles without a 64-bit division: on the Cortex-M0+ it took about 1.2 KiB of flash (`__aeabi_uldivmod`) and ran on every OUT packet (USBD-3).
- `descriptors!` no longer trips clippy's `out_of_bounds_indexing` on a device without BOS or MS OS 2.0 descriptors (USBD-1).

## [0.2.55] - 2026-11-08

### Added

- `bedrock_usb::v4`, the driver for the usb_v4 peripheral with 32-bit USB SRAM (G0B1 first): CHEPnR writes with invariant and toggle values, USB SRAM word copies, start-up, an interrupt handler that handles the bus reset itself, `Ep0` for the control state machine, typed `BulkOut` / `BulkIn` (single- or double-buffered) and `InterruptIn` checked against the descriptors at compile time, enable and halt with DATA0, the ES0548 2.16.1 wait before every OUT read. `state!` declares the shared state sized by the layout. Feature `embassy-stm32`: the interrupt handler for `bind_interrupts!` (shares the G0's `USB_UCPD1_2` with UCPD) and `embassy::new` on `Peri<USB>`; `v4::on_interrupt()` for bare firmware. Feature `sim`: the simulated peripheral the host tests run on (USBD-3).

### Fixed

- `descriptors!` no longer trips clippy's `out_of_bounds_indexing` on a device without BOS or MS OS 2.0 descriptors (USBD-1).

## [0.2.54] - 2026-11-08

### Added

- `bedrock_usb_ch9`: `bedrock-usb-ch9`, a nusb-based host tool that runs USB chapter 9 checks (descriptors at a
  spread of wLength, halt and toggle on each bulk endpoint, SET_CONFIGURATION / SET_INTERFACE loops, bus resets)
  against any USB device, without depending on `bedrock_usb` (USBD-6).

## [0.2.53] - 2026-11-08

### Added

- `bedrock_usb::control`, the EP0 state machine with no registers: SETUP, IN done, OUT data and bus reset in; what to arm on EP0 (send a packet, receive, status, stall) and what to change elsewhere (address, configuration, alternate setting, halt with the toggle reset) out. It answers the chapter 9 standard requests from the `descriptors!` tables, the MS OS 2.0 descriptor set and WebUSB's GET_URL, writes descriptors packet by packet straight from flash (strings encoded on the fly, runtime strings from the handler), ends IN data stages by USB 2.0 §5.5.3 (a ZLP only when the data is shorter than wLength and a multiple of the packet size), takes the address after SET_ADDRESS's status stage, and hands everything else to the class handlers, a tuple dispatched without `dyn`. Host tests drive it as a host would over a table of chapter 9 cases. About 2.9 KiB of code at opt-level z on thumbv6m for a Donguru-like device (USBD-2).

## [0.2.52] - 2026-11-08

### Added

- `bedrock_usb`, a USB full-speed device stack for STM32 fixed at compile time, first part: the shared types (endpoint address and direction, bulk / interrupt, `Single` / `Double` buffering as a value and as zero-sized types, the setup packet, standard request and descriptor codes), `desc` with the device as a `const` value and every descriptor as `const fn` output into `[u8; N]` (device, configuration with IADs, interfaces and alternate settings, endpoints, class-specific blobs, strings and string 0, BOS with the USB 2.0 extension and the WebUSB and MS OS 2.0 platform capabilities, the MS OS 2.0 descriptor set with function subsets), `layout` with the endpoint registers and USB SRAM of the usb_v4 peripheral (buffer table, packet buffers, initial descriptor words) and its checks against RM0444, and `descriptors!`, which names the arrays and the layout and fails the build on a device the descriptors or the peripheral can't serve. Donguru's descriptor set comes out byte for byte as embassy-usb's `Builder` writes it (golden test) (USBD-1).

## [0.2.51] - 2026-11-07

### Changed

- docs: internal references removed

## [0.2.50] - 2026-11-05

### Changed

- `bedrock_clocks` works in exact_units types: every frequency, limit and target is an `Exact<Hertz>`, VDD an `Exact<Volt>`, a target's tolerance a `Tolerance`, a steer range `Ppm<i32>` ends; the crate's own `ratio` module (`Ratio`, `Hz`) is gone (RCC-1). **Breaking** for code that builds a `Config`.
- `bedrock_clocks` knobs are bounded types: `Divm`, `Divn`, `Divpqr` and `Fracn` are exact_units `Fixed` with the RM0468 field range as their `Range` (FRACN in steps of 1/8192, 0 excluded), HSIDIV, D1CPRE / HPRE and the APB prescalers are enums. A value its register can't hold doesn't construct: `divm`, `divn`, `divpqr`, `fracn`, `HsiDiv::from_ratio`, `Hpre::from_ratio`, `Ppre::from_ratio` and `Pll::from_ratios` refuse it with a `KnobError` naming the field, the allowed values and the RM section, the checks the checker ran on plain integers before (RCC-1).
- `bedrock_clocks::h72x::Regs` holds stm32-metapac register types, built with the PAC's setters (the setters aren't `const`, so `clocks.rs` still carries the words); one mux table serves the checker and the encoder (RCC-3).
- A target outside its tolerance reads as exact_units' `OffTarget`: `79.99998046875 MHz is -0.244140625 ppm off 80 MHz, outside ±0.1 ppm` (RCC-1).

## [0.2.49] - 2026-11-04

### Changed

- Quantity conversions follow wire_weaver STD-102 (`ww_si` on the `exact_units` integer kernel): `bedrock_sync` steer points read the local time with `to_in::<u32>(Micro, Truncate, Wrap)`, `bedrock_can` reads bit rate, clock and bus-off recovery time with `to_in::<u32>(.., Truncate, Checked)`. Needs `cargo update -p wire_weaver -p exact_units`; the results on integers are the same.

## [0.2.48] - 2026-11-04

### Changed

- `exact_units` is a git dependency without `rev` (Cargo.lock pins the commit); a commented-out `[patch]` block in the workspace `Cargo.toml` switches to `../exact_units` for local work. The next build needs `cargo update -p exact_units`, and `cargo tree -d` must show one exact_units

## [0.2.47] - 2026-11-03

### Added

- `bedrock_crash::rp::UPDATE_PENDING`, `update_pending` and `ResetFlags::updated`: `Updated` carried through BOOTSEL in the same scratch register, since the boot ROM erases all SRAM (and the record) before BOOTSEL (ROB-14).

### Fixed

- `bedrock_crash::rp`: RP2040 / RP2350 crash records no longer vanish as a power loss (ROB-14). `CHIP_RESET` keeps `HAD_POR` from the power-up across `SYSRESETREQ` and the boot ROM's reboots, so every reset read `PowerOn` and `boot` wiped the record. New `CHIP_RESET_SCRATCH`, `CHIP_RESET_SEEN` and `chip_reset_fresh`: a marker in `WATCHDOG.SCRATCH1`, which every chip-level reset clears, tells a fresh `CHIP_RESET` from a stale one.

## [0.2.46] - 2026-11-03

### Changed

- WireWeaver comes from git only, pinned to a commit in `Cargo.lock`: the committed `[patch]` in
  `.cargo/config.toml` that pointed it at the sibling `../wire_weaver` is gone, so `--locked` lint and test give the
  same result on every PC, whatever commit (if any) the sibling is at. Co-development: `just dev-local` / `just
  dev-git` switch a gitignored `.cargo/dev-local.toml` (made from `.cargo/sibling-patch.toml`, included by
  `.cargo/config.toml`); bump with `cargo update -p wire_weaver` (BLD-10).

## [0.2.45] - 2026-11-03

### Changed

- `just test-all` (the release gate's full run) uses `cargo nextest` instead of four separate `cargo test`
  invocations, cuts test-binary debug info to `line-tables-only` with `split-debuginfo = "unpacked"`
  (`[profile.test]`), and folds the `bedrock_led` / `bedrock_sync` / `bedrock_rom_boot` extra-feature passes into
  one nextest run (`-p bedrock_led -p bedrock_sync -p bedrock_rom_boot --features pkg/feature,...`) instead of
  three separate `-p PKG --all-features` runs, so `wire_weaver` and `embassy-time` compile once for all three
  instead of once per crate; the no-extra-features workspace run stays separate, since it is the only run that
  still exercises `bedrock_led` / `bedrock_sync` / `bedrock_rom_boot`'s HAL-free, feature-off build. Doctests still
  run through plain `cargo test --doc` (nextest doesn't run them) for both feature sets.
  Same 234 nextest-run tests and 3 passed doctests (237 total) before and after, verified by `cargo nextest list`
  and the doctest pass/ignore counts, name for name. Measured on one of our PCs (14 cores; its global cargo config
  already set `debug = "line-tables-only"` for `profile.test`, so that part of the win doesn't show here, only
  `split-debuginfo` and the folded feature passes do): clean target dir, 14 jobs, 111.4s/4.07 GB/5.5G →
  113.1s/3.58 GB/4.8G; clean, 8 jobs, 119.9s/2.65 GB/5.5G → 101.5s/2.52 GB/4.8G; warm target dir is ~2-3s and
  under 0.25 GB either way, before and after. The gate's own learned peak was 19.5 GB at 24 jobs on another of our PCs for
  only 237 tests that each run in under 0.1s, all in compiling and linking (2026-11-03).

## [0.2.44] - 2026-11-03

### Added

- `bedrock_clocks`: exact STM32H72x/73x (RM0468) clock planning on the host. The tree is evaluated as exact
  rationals, checked against RM0468 Rev 3, DS13311 Rev 3, ES0491 Rev 9 and AN5337 Rev 4 with every finding naming
  its config key, value, range and document section, and written as a reviewable `clocks.rs` (register words with
  their fields, exact frequencies as exact_units constants, FRACN steer ranges). Every voltage scale VOS0..VOS3 is
  supported with its own limits and flash wait states; VOS0 needs `allow.vos0_lifetime`, the CPU boost
  `allow.cpu_boost_tcm_ecc_off` (RCC-1, RCC-3).
- `bedrock_clocks_rt`: applies a `clocks.rs` plan at boot on the H72x/73x without a PAC: fixed writes and bounded
  ready-waits in the RM0468 order, the supply configuration written once and read back (a clear error when an
  earlier writer locked another one), `verify` readback naming the first register that differs, and `set_fracn`
  within the planned steering range, holding PLLxFRACEN low long enough for the new FRACN to latch (RCC-4).

## [0.2.43] - 2026-11-03

### Fixed

- `firmware_template_skill` 0.2.43: firmware_template_skill/CHANGELOG.md, section [Unreleased]

## [0.2.42] - 2026-11-03

### Added

- `bedrock-lint` executor checks EXE-1 (deadline task beside bulk work on the thread executor, a candidate), EXE-2
  (blocking call in interrupt context), EXE-4 (interrupt executor not below the interrupts that wake it), EXE-5
  (executor on a vector a driver binds or a used peripheral raises), EXE-6 (state shared across contexts behind a
  thread-only mutex or `static mut`), EXE-7 (unbounded drain or log loop without a yield), EXE-8 (request handler
  awaiting a bus), EXE-9 (no-op waker), EXE-12 (`async fn` that never awaits) and EXE-13 (ring reader without
  batching). The model resolves calls by name and traces each spawner to its executor, so a check knows which code
  runs in interrupt context and which in thread mode (LINT-3).
- `bedrock-lint` interrupt and DMA source checks: IRQ-1 (flags cleared wholesale), IRQ-2 (status register cleared
  with `modify()`, always a candidate), IRQ-4 (several drivers on one shared NVIC vector), IRQ-5 (interrupt
  unmasked without a handler bound or `bind_interrupts!` binding, and M_CAN `ILS` routed without `ILE`), IRQ-6
  (nested disable / enable of interrupts by hand), IRQ-8 (`DefaultHandler` missing, or present but not counting
  or logging), DMA-2 (D-cache on with DMA in use and no clean / invalidate or MPU setup, on an M7 part), DMA-4
  (a DMA ring consumer whose overrun isn't counted with `cnt!`) and DMA-6 (STM32G0B1 / G0C1 UCPD_TXDR written by
  software instead of DMA, ES0548 2.17.1) (LINT-3).

## [0.2.41] - 2026-11-03

### Added

- bedrock-lint source checks for boot, supply, flash, clocks, errata, external chips, USB and logging: BOOT-1,
  BOOT-2, BOOT-10, PWR-1, PWR-3, PWR-4, FLS-1 to FLS-4, CLK-3, CLK-5, ERR-2, ERR-4 to ERR-8, ERR-11, EXT-4, EXT-7,
  EXT-12, USB-1, USB-3, LOG-1, and the source half of SIZ-5 beside its ELF half (`Debug2Format`, a panic handler
  that formats, `unwrap` on a sure `Result`), each with a fixture; chip-limited ones run on the families they name
  (LINT-11).

## [0.2.40] - 2026-11-03

### Added

- `bedrock-lint` checks on host input: HOST-1 (a panic a host value reaches in a WireWeaver handler or a function it
  hands the value to: `unwrap`, indexing, division, overflow, `assert!`, `todo!`), HOST-3 (a host value's unknown
  variant mapped to a default instead of refused), HOST-5 (a truncated or oversized request refused without a
  counter) (LINT-6).
- `bedrock-lint` counter checks: CNT-1 (an `Err` arm, `if let Err`, `is_err()`, `let Ok(..) else` or a select's
  timer arm that neither counts, hands the error on nor panics) and CNT-2 (`&mut`, `as_mut_ptr` or a u64 pointer on
  the `cnt` counter buffers) (LINT-6).
- `bedrock-lint` fault checks: FLT-1 (HardFault missing or spinning), FLT-2 (defmt, `cnt!`, `unwrap` or a panic in
  HardFault / DefaultHandler), FLT-3 (`exc_return!()` not HardFault's first statement), FLT-4 (UsageFault,
  MemManage, BusFault handlers missing or not enabled on M3 and up), FLT-5 (reset cause never read), FLT-7 (no
  watchdog, or one fed from an interrupt or a loop that only waits), FLT-8 (no boot-loop rescue), FLT-9 (USB
  firmware that waits for a healthy mark but never calls `usb_configured()`) (LINT-6).
- `bedrock-lint` pin checks: PIN-1 (a GPIO driver dropped at once or when `main` returns), PIN-2 (an `.await`, a
  spawn or a USB device before the first output is set up), PIN-4 (RP FUNCSEL switched at run time, a GPIO on a
  stolen pin), PIN-6 (a pin taken with `steal()` that has another owner), PIN-8 (unused pins left floating on STM32
  families that reset to inputs), PIN-9 (a pin map chosen by a cargo feature), PIN-16 (G0 pin read before the UCPD
  strobe, or the strobe cleared again) (LINT-6).

## [0.2.39] - 2026-11-03

### Added

- `bedrock_lint` config checks (LINT-4): CFG-1 (probe-rs runner without `--probe VID:PID`), CFG-2 (probe-rs
  `download` + `reset` chained on F0/G0/L0), CFG-4 (a git dependency not covered by an active `[patch]` on its
  source), CFG-5 (embassy-stm32's chip feature not the board's chip, STM32 only), CFG-6 (thumbv6m without
  portable-atomic's critical-section feature where static_cell needs CAS), CFG-7 (no bedrock_build dependency, so
  a dirty build carries no mark), SIZ-3 (a per-package `opt-level` override under `lto = "fat"`, which does
  nothing), SIZ-4 (release profile missing `codegen-units = 1`, `lto` or `panic = "abort"`), LOG-2
  (`DEFMT_LOG`/`DEFMT_RTT_BUFFER_SIZE` not set explicitly when defmt is a dependency), CLK-2 (embassy-stm32's
  `time-driver-any` feature, the cfg half), MEM-1 (`FLASH`'s length in memory.x reaching into a reserved region),
  MEM-2 (a NOLOAD RAM section with more than a `*(...)` line in its body), MEM-7 (a flash partition's helper
  symbols written as an absolute address while a sibling's subtract the flash base, STM32's fixed flash address
  space tells a partition from a RAM helper symbol), MEM-12 (defmt without a `-Tdefmt.x` build-script directive,
  the cfg half), CNT-3 (a `*-macros`/`*-derive` crate and its runtime crate not pinned to the exact same version),
  EXE-10 (embassy-executor's `platform-cortex-m` together with a HAL's own `executor-thread`/`executor-interrupt`).
  CFG-3, CFG-8, SIZ-2, MEM-8 and MEM-11 are not automated yet: each needs more than `Cargo.toml`, the cargo
  configuration, `build.rs`, `memory.x` and `bedrock_fw.json` give (the justfile, CI knowledge, or a per-chip flash
  page-size table), see FEATURES.md LINT-4.

## [0.2.38] - 2026-11-03

### Changed

- `bedrock_crash`: a panic record keeps the return addresses found on the stack (up to 32, innermost first), the call chain to the panic site, instead of the 32 words above `capture_panic`'s own frame (ROB-13). `is_return_address` is the test it uses (Thumb bit, inside `.text`, after a `BL` / `BLX`). A host turns them into `file:line` with the ELF, which keeps panics readable in firmware built without panic locations (`-Zlocation-detail=none`). Fault records are unchanged.

## [0.2.37] - 2026-11-03

### Fixed

- The workspace builds from a fresh checkout again: `.cargo/config.toml`'s `[patch."https://github.com/vhrdtech/wire_weaver"]`
  names `shrink_wrap` too, so exact_units (pulled in by `ww_si`, used by `bedrock_sync`) uses the sibling
  checkout's shrink_wrap and not a second one from git (E0277 `SeriesCells`/`SeriesColumns`/`SeriesStore` in
  `ww_si`). `just test` and `just lint` pass clean again.
- `just lint` and `just test` pass `--locked` on every `cargo` call: the `../wire_weaver` path patch makes
  `Cargo.lock` sensitive to whatever commit that sibling checkout is at, and without `--locked` a moved sibling
  made these gate recipes silently rewrite `Cargo.lock` instead of erroring.

## [0.2.36] - 2026-11-03

### Added

- `bedrock_lint` and its CLI `bedrock-lint` (crate `bedrock_lint_cli`): reads a firmware crate (source with syn,
  `Cargo.toml`, `.cargo/config.toml`, `build.rs`, `memory.x`, `bedrock_fw.json`) into a model and runs the
  automatic checks of the catalogue on it: first STK-1 (flip-link not the linker), STK-2 (unknown `cargo:` key in
  build.rs), STK-4 (cortex-m-rt `paint-stack` on) and EXE-3 (interrupt executor started before its priority is
  set). Text, JSON and SARIF reports, waivers with a reason in the firmware's files, a baseline, `explain`,
  `checks list`, `model` (LINT-2).
- `bedrock-lint check --elf <ELF>` runs the elf checks on the linked firmware: STK-3 (stack not below .data / .bss,
  or no room), STK-5 (a `StaticCell::init` by value with a big frame), STK-6 (a frame over the budget, a worst-case
  stack depth over the stack, recursion), SIZ-1 (a memory.x region over 90 % used), SIZ-5 (core::fmt linked in, and
  from where), SIZ-6 (a big `.data` initializer), MEM-3 (startup init over `.uninit`), MEM-6 (BKP counters not at the
  backup registers), MEM-10 (an RWX segment or a writable section in flash), DMA-1 (H7 DMA buffers in DTCM), PERF-2
  (64-bit and 32-bit division and multiply routines on an M0+, with the callers), PERF-3 (a RAM function inlined
  back into flash) and ERR-3 (G0B1 code in flash bank 2). Thresholds in `[limits]` of `bedrock-lint.toml`. Frames
  and calls are read from the Thumb code (prologues, `bl`), without a disassembler (LINT-5).
- `bedrock-lint frames <ELF>`: the largest stack frames and the deepest call path from `Reset` (LINT-5).

## [0.2.35] - 2026-11-03

### Added

- `bedrock_led::code` (DEV-18): blink codes, the same on every board, for a firmware that won't start: one long flash, then `Code` short flashes, a pause, repeated for about 10 s (`DURATION_MS`), red (`COLOUR`) on an RGB LED. `blink(code, set_led, delay_ms)` is blocking and HAL-free, so it runs before any init; `steps` and `period_ms` give the pattern. Code 1 `UnknownRework` (wire_weaver STD-101: a rework the image doesn't know and no allowance), code 2 `RecordUnreadable`. The table a person reads is `book/blink_codes.md`.

## [0.2.34] - 2026-11-03

### Added

- Detail pages for the catalogue's PIN, CLK, ERR, EXT, USB, HOST, CFG, PERF and TEST categories
  (`book/checks/{pin,clk,err,ext,usb,host,cfg,perf,test}.md`): what goes wrong, why, our example, the fix, how
  it's detected, and the errata quoted from the document where one applies, linked from `book/checks.md` (LINT-8).

## [0.2.33] - 2026-11-03

### Added

- `bedrock_lint` and its CLI `bedrock-lint` (crate `bedrock_lint_cli`): reads a firmware crate (source with syn,
  `Cargo.toml`, `.cargo/config.toml`, `build.rs`, `memory.x`, `bedrock_fw.json`) into a model and runs the
  automatic checks of the catalogue on it: first STK-1 (flip-link not the linker), STK-2 (unknown `cargo:` key in
  build.rs), STK-4 (cortex-m-rt `paint-stack` on) and EXE-3 (interrupt executor started before its priority is
  set). Text, JSON and SARIF reports, waivers with a reason in the firmware's files, a baseline, `explain`,
  `checks list`, `model` (LINT-2).

## [0.2.32] - 2026-11-03

### Added

- Detail pages under `book/checks/` for the first half of the catalogue (EXE, IRQ, DMA, STK, MEM, SIZ, FLT, BOOT,
  PWR, FLS, LOG, CNT): what each check catches, why it matters, an example, how it's checked and the fix (LINT-7).

## [0.2.31] - 2026-11-03

### Added

- Firmware check catalogue `book/checks.md`: 177 checks from our boards' bugs and the firmware checklist, by ID,
  severity and where each is checked, with a review checklist and a bring-up checklist condensed from it (LINT-1).

## [0.2.30] - 2026-10-29

### Added

- `boardmap extract --rename PATTERN=REPLACEMENT` renames a pad's net/pin by a whole-string regex (`$1` groups,
  repeatable, first match wins) before anything else sees it, for a vendor schematic that names a pin its own way:
  Raspberry Pi's own Pico design calls its GPIOs `GPIO0`, `GPIO26_ADC0`, ...; `--rename '^GPIO(\d+)(_ADC\d)?$=GP$1'`
  turns them into the `GP0`.. names the rest of boardmap and the generator expect (MAP-13).

## [0.2.29] - 2026-10-29

### Added

- `boardmap extract --pin-names REGEX=REPLACEMENT` renames the pin names a symbol gives the MCU's pads
  (`GPIO38_47` → `GP38` for rePort B200A's RP2350B) (MAP-10).

### Fixed

- boardmap extract reads the outline an enclosure footprint carries (`fp_line` / `fp_arc` on `Edge.Cuts`, KiCad 10
  boards like rePort B200A) and `gr_rect` outlines; before, such a board failed with "no board outline" (MAP-1).

## [0.2.28] - 2026-10-29

### Added

- boardmap: `labels = "outside"` for a header lying across the board, its labels turned on their side above the top
  row and below the bottom row (MAP-11).

### Fixed

- boardmap on BGA boards: pads on KiCad's `unconnected-...` nets get no pin table row (a "Not connected on the board"
  line lists them), two MCU pins on one net get a row each, `PH0-OSC_IN`-style pin names count as the pin, and net
  labels drop the hierarchical sheet path (MAP-11).

## [0.2.27] - 2026-10-29

### Fixed

- `firmware_template_skill` 0.2.27: firmware_template_skill/CHANGELOG.md, section [Unreleased]

## [0.2.26] - 2026-10-29

### Fixed

- boardmap reads MCU pin names from symbols that append the pad number (`PC13_1`) and name the G0's remap pads
  either way round (`PA9/PA11`), and shows hierarchical sheets' nets without their path (MAP-12).

## [0.2.25] - 2026-10-29

### Fixed

- `firmware_template_skill` 0.2.25: firmware_template_skill/CHANGELOG.md, section [Unreleased]

## [0.2.24] - 2026-10-29

### Added

- boardmap names MCU pins after the pads' KiCad pin functions where the nets carry functional labels (`LED` is
  `PB14`), and drops KiCad's root-sheet `/` from net names; the pin table shows the label next to the pin (MAP-10).

### Changed

- boardmap: the pin table leaves out the Arduino column on a board without aliases, "taken" also covers a pin wired
  to a part of the board for good, `+5V0`-style rails get their power colour, and a narrow board's bottom view
  shortens its title (MAP-10).

## [0.2.23] - 2026-10-29

### Fixed

- `firmware_template_skill` 0.2.23: firmware_template_skill/CHANGELOG.md, section [Unreleased]

## [0.2.22] - 2026-10-29

### Added

- `bedrock_can` 0.1.0: an FDCAN (M_CAN) channel as `ww_can_bus::Can` without a HAL, from B135's `b135_board::can`
  with the kernel clock and message RAM layout as parameters (`Controller::h7`, `h7_half`, `g0`): bit timing,
  configuration and filter checks, frames to send, error state (DEV-17)

## [0.2.21] - 2026-10-28

### Fixed

- `firmware_template_skill` 0.2.21: firmware_template_skill/CHANGELOG.md, section [Unreleased]

## [0.2.20] - 2026-10-28

### Fixed

- `firmware_template_skill` 0.2.20: firmware_template_skill/CHANGELOG.md, section [Unreleased]

## [0.2.19] - 2026-10-28

### Fixed

- `firmware_template_skill` 0.2.19: firmware_template_skill/CHANGELOG.md, section [Unreleased]

## [0.2.18] - 2026-10-25

### Added

- `boardmap --version` names the git SHA and build time, so an installed build can be identified exactly (MAP-9).

### Changed

- `bedrock_board`'s NUCLEO-G0B1RE example moved to the template's board preset
  (`firmware_template_skill/scripts/data/boards/nucleo_g0b1re/`), one copy for both (MAP, TPL-45).

## [0.2.17] - 2026-10-24

### Fixed

- `firmware_template_skill` 0.2.17: firmware_template_skill/CHANGELOG.md, section [Unreleased]

## [0.2.16] - 2026-10-24

### Added

- `bedrock_build::serialize_compact_build_info`: `compact()` alone, for a crate without defmt (BLD-2).

### Changed

- The workspace takes WireWeaver by git, not by path; local work builds against `../wire_weaver` through the
  `[patch]` in `.cargo/config.toml` (BLD-8). `bedrock_build` / `bedrock_build_info` taken from git, and
  `cargo install --git https://github.com/romixlab/embedded_bedrock bedrock_board_cli`, now build on a PC without a
  wire_weaver checkout. `bedrock_led`, `bedrock_sync` and `bedrock_rom_boot` take their WireWeaver crates through
  the workspace too (`bedrock_rom_boot` with `ww-dfu` resolves from git).

### Fixed

- `bedrock_build` on `build-info-common` 0.0.46, the version `build-info-build` in the template uses: firmware
  build scripts failed with mismatched `BuildInfo` types (BLD-2).

## [0.2.15] - 2026-10-23

### Added

- `bedrock_rom_boot` (DEV-16): firmware updates through the STM32 ROM bootloader for G0 and H7 (H72x-75x), taken from Donguru and B135: boot word in the last backup register (Donguru's format, so Donguru keeps reading it), `early()` before the HAL's init jumps into the ROM on request (AN2606) and resets once after the ROM's leave, boot-loop rescue after three boots without a healthy mark, the ROM's USB serial number; feature `embassy` for the reboot task and the healthy watch, feature `ww-dfu` for `ww_dfu` `BootControl` and `UpdateNode` answers (`Profile::InPlace`, always `Confirmed`, `reboot(Updater)` into the ROM). No HAL dependency: raw RM addresses.

## [0.2.14] - 2026-10-23

### Fixed

- `firmware_template_skill` 0.2.14: firmware_template_skill/CHANGELOG.md, section [Unreleased]

## [0.2.13] - 2026-10-23

### Added

- `bedrock_board` and `boardmap` (MAP-1..5): board infographics from a PCB file and a TOML description: top and
  bottom views with every header pin labelled and coloured by what it is for, solder bridges with their default,
  a power tree and a pin table; nets joined across fitted solder bridges; SVG and PNG. Example and first user: the
  NUCLEO-G0B1RE (`bedrock_board/examples/nucleo_g0b1re/`).

## [0.2.12] - 2026-10-22

### Added

- `just test --changed` runs only the workspace crates changed against main and their dependents (nextest's `rdeps()`); plain `just test` runs everything, as `just test-all` does.

## [0.2.11] - 2026-10-22

### Fixed

- `firmware_template_skill` 0.2.11: firmware_template_skill/CHANGELOG.md, section [Unreleased]

## [0.2.10] - 2026-10-22

### Added

- `bedrock_sync` (DEV-13, wire_weaver SRV-31): one steerer at a time. `Steer::steerer` (the point's
  `ww_timebase::Steerer::id`, 0 for points that name nobody); of the host's points, `SharedClock` follows one steerer
  while its points keep coming within `Config::holdover_after_us` (3 s) and only notes another one's
  (`Steered::OtherSteerer`); once the followed one has been quiet that long, the next steerer's point takes over,
  slewed and with a new `generation` as any switch. `SharedClock::steerer`, `SharedClock::config`.
  `ClockServer::sync_status` fills `SyncStatus::steerer` (the followed or last followed host) and `noted` (the last
  other steerer, within the holdover time), names kept in fixed buffers of `clock::NAME_MAX` (24) bytes, cut at a
  char boundary.

### Changed

- `bedrock_sync`: `ClockServer::steer` / `steer_with` take `&mut self`; `Steer` has the new `steerer` field (0 for
  a sync line's points), `Steered` the new `OtherSteerer` variant; `sync_status` returns `SyncStatus<'_>` (the
  wire_weaver `ww_timebase` types carry a lifetime now).

## [0.2.9] - 2026-10-21

### Added

- `bedrock_led::look` (DEV-15): the bedrock look, what a status LED shows for what it means, the same on every
  board: `OK` (3 s breath), `BUSY` and `WARN` (1.5 s breath), `FAULT` (steady), `ALERT` (250 ms blink),
  `HEARTBEAT` (300 ms flash every 1.5 s), `IDENTIFY`, `OFF`, as `Look { mode, colour }` with the palette in
  `look::colour` (`OK` green, `WARN` amber, `FAULT` red, `STORAGE` blue), `Look::in_colour`, `Look::under` (the
  `ww_indication` mode, feature `ww-indication`). Every period divides `CYCLE_MS` (3 s), so on shared time all looks
  of all boards start together.
- `bedrock_sync` (DEV-13): `State::Acquiring`, `Config::lock_within_us` (2 ms) and `Config::acquire_slew_ppm` (5 %),
  `SharedClock::slew_left_at`; `ClockServer::sync_status` fills `SyncStatus::slew_us`.

### Changed

- `bedrock_sync` (DEV-13): `Locked` means within the tolerance now, not just "points come in": the clock is
  `Acquiring` while the offset still to slew plus the source's error is above `lock_within_us`, `Locked` once within,
  and back to `Acquiring` when a point finds it more than twice that off or steps it. While acquiring it slews at 5 %
  (250 ms in 5 s; was 1 %, 25 s), once locked at 1 % as before; shared time still never jumps or goes back.

## [0.2.8] - 2026-10-21

### Added

- `bedrock_sync` (DEV-13): `ClockServer::steer_with`, `Clock::steer` on a board with an `Oscillator` backend (first user: B135's H725 PLL1 / PLL2 FRACN).

## [0.2.7] - 2026-10-21

### Added

- `bedrock_sync` 0.1.0 (DEV-13): the shared clock for bedrock firmware, the device side of wire_weaver's host clock
  sync. `SharedClock` disciplines the local clock onto UTC from steer points (a locked sync line beats the host),
  slews instead of stepping, holdover and free with a growing error estimate, an explicit source list (`Sources`:
  `[Line(IrigB)]` never lets a PC steer the board), `local_at` for scheduled actions; no
  libcall on the Cortex-M0+ in the per-tick path. `Oscillator` lets a chip with a fractional PLL take the rate in
  hardware. Feature `embassy`: `Sync` in a `static` with `wait_until_shared`; `ww-timebase`: `ClockServer`, the
  bookkeeping of a `ww_timebase::Clock` server.
- `bedrock_led` (DEV-14): animations aligned to shared time, `level = f(t mod period)` on UTC, so boards breathe in
  phase: `SharedTime`, `Animation::align`, `Leds::align`, `Indication::run_with` (shared time read every tick).
  Without shared time everything runs as before; per-tick math stays 32-bit on the Cortex-M0+.

## [0.2.6] - 2026-10-21

### Fixed

- `bedrock_template/`: the manifests are `Cargo.toml.liquid` (cargo-generate drops the suffix), so cargo no longer
  prints parse errors for them when a firmware takes `bedrock_crash` from git (TPL-20).

## [0.2.5] - 2026-10-21

### Added

- `bedrock_led` 0.1.0: status LED animation for bedrock firmware (DEV-12), taken out of Donguru and rePort. Off / On /
  Breath / Blink with eased fades, gamma, a perceptual peak brightness and an identify blink, u32 math only (the
  smoothstep exact and monotonic without 64-bit libcalls), HAL-free and host-tested; `Leds<N>` for several LEDs and
  RGB LEDs (colour as per-channel peak) under one indication; `Pwm` over embedded-hal `SetDutyCycle` with an
  active-low option; feature `embassy` for the `static` indication (in `.bss`, one critical section per tick) and its
  task loop, `ww-indication` for the brightness peaks and identify bookkeeping of a `ww_indication::Indication`
  server.
- `just test` and `just lint` for the workspace.

## [0.2.4] - 2026-10-19

### Fixed

- `firmware_template_skill` 0.2.4: firmware_template_skill/CHANGELOG.md, section [Unreleased]

## [0.2.3] - 2026-10-19

### Fixed

- `firmware_template_skill` 0.2.3: firmware_template_skill/CHANGELOG.md, section [Unreleased]

## [0.2.2] - 2026-10-16

### Changed

- Docs: product names written WireWeaver and ShrinkWrap in prose

## [0.2.1] - 2026-10-16

### Added

- `bedrock_crash` 0.1.0: crash capture for Cortex-M firmware (ROB-11). A `HardFault` / panic handler saves cause,
  uptime, registers and fault status, up to 32 stack words, a message and the build id into a 376-byte `.uninit`
  record with magic and CRC-32, then resets; `boot()` keeps it across resets (never reads RAM after power loss),
  counts boots (and the boots since the crash was saved, `Crash::boots_since`, 0 = the last reset was the crash) and
  gives a `Snapshot` for a `ww_firmware_info::LastReset` server; `clear()`, `reset_with(Updated)`.
  Reset-cause decoding for STM32 (`RCC_CSR` / `RCC_RSR` flags) and RP2040 / RP235x (`CHIP_RESET`,
  `WATCHDOG.REASON`). No WireWeaver dependency.

## [0.2.0] - 2026-10-07

### Added

- AGENTS.md (repository rules), FEATURES.md (replaces the README checklists, includes the device contract) and this
  changelog.

## [0.1.0] - 2026-09-29

Not published. Reconstructed from git history.

### Added

- `bedrock_build_info`: build-info types with CRC, serialized with WireWeaver (BLD-1).
- `bedrock_build`: build-script helper embedding build info, RAM linker script (BLD-2, BLD-6).
- `bedrock`: probe-rs prototype reading build info from a target, ELF symbol scan (CLI-2).
- `bedrock_cli`, `fw_registry`: empty crates (CLI-1).
- `bedrock_template`: cargo-generate firmware template (TPL-20), superseded by `firmware_template_skill/` from
  September 2026.
