//! `device.boot` (`ww_dfu::BootControl`) and `device.dfu.node` (`ww_dfu::UpdateNode`) for a firmware the ROM
//! bootloader updates in place (feature `ww-dfu`): the boot state is always `Confirmed`, there is nothing to revert
//! to, `reboot(Updater)` enters the ROM bootloader. The `dfu` module needs no STM32 family feature, so RP firmware
//! (BOOTSEL, `ww dfu rp flash`) uses it too. The server's handlers forward here:
//!
//! ```ignore
//! fn device_boot_boot_state(&mut self, _cx: ..) -> RpcResult<BootState> {
//!     Ready(bedrock_rom_boot::dfu::boot_state())
//! }
//! fn device_boot_confirm(&mut self, _cx: ..) -> RpcResult<Result<(), Error>> {
//!     Ready(bedrock_rom_boot::dfu::confirm())
//! }
//! fn device_boot_revert(&mut self, _cx: ..) -> RpcResult<Result<(), Error>> {
//!     Ready(bedrock_rom_boot::dfu::revert())
//! }
//! fn device_boot_reboot(&mut self, _cx: .., into: BootTarget) -> RpcResult<Result<(), Error>> {
//!     // resets REPLY_MS later, from the task running reboot_when_asked (features `embassy` and a family)
//!     bedrock_rom_boot::request_reboot(bedrock_rom_boot::dfu::reboot_target(into));
//!     Ready(Ok(()))
//! }
//! fn device_dfu_node_node(&mut self, _cx: ..) -> RpcResult<NodeInfo<'_>> {
//!     Ready(bedrock_rom_boot::dfu::node("Nucleo G0B1RE", bedrock_rom_boot::fell_back()))
//! }
//! ```

use crate::Reboot;
use crate::tbyb::TrialState;
use ww_api::prelude::MaxLen;
use ww_dfu::{
    BootState, BootTarget, Error, GeometryId, LastResult, NodeInfo, Offers, Outcome, Profile, Role,
    Seal, SecurityCounter, SlotSwitch,
};

/// `BootControl::boot_state`: the running image is the only one, always confirmed.
pub const fn boot_state() -> BootState {
    BootState::Confirmed
}

/// `BootControl::confirm`: nothing on trial, `Ok` without effect.
pub const fn confirm() -> Result<(), Error> {
    Ok(())
}

/// `BootControl::revert`: no previous image to go back to (`ww_dfu`: `Unsupported` on [Profile::InPlace]).
pub const fn revert() -> Result<(), Error> {
    Err(Error::Unsupported)
}

/// Where `BootControl::reboot` goes: the updater is the ROM bootloader.
pub const fn reboot_target(into: BootTarget) -> Reboot {
    match into {
        BootTarget::App => Reboot::App,
        BootTarget::Updater => Reboot::Rom,
    }
}

/// `UpdateNode::node`: the firmware in place, updated by the ROM bootloader (`device.boot` only, like an RP2350 with
/// BOOTSEL), images not sealed (no image descriptor, so no `app`, a zero security floor, no manifest). `product` is cut to
/// `ww_dfu::MAX_PRODUCT_LEN` bytes at a character boundary; `fell_back` (the runtime's `fell_back`) makes the last
/// result `Recovery`: the ROM took over after a boot loop. Requested updates are not tracked.
pub fn node(product: &str, fell_back: bool) -> NodeInfo<'_> {
    let mut len = product
        .len()
        .min(usize::from(ww_dfu::MAX_PRODUCT_LEN.get()));
    while !product.is_char_boundary(len) {
        len -= 1;
    }
    NodeInfo {
        role: Role::App,
        profile: Profile::InPlace,
        product: MaxLen::new_unchecked(&product[..len]),
        geometry: GeometryId(0),
        seal: Seal::Unsigned,
        app: None,
        security_floor: SecurityCounter(0),
        manifest_digest: None,
        boot_state: BootState::Confirmed,
        last_result: LastResult {
            outcome: if fell_back {
                Outcome::Recovery
            } else {
                Outcome::Nothing
            },
            version: None,
        },
        offers: Offers {
            boot_control: true,
            inventory: false,
            stage: false,
            stage_bulk: false,
        },
    }
}

/// `BootControl::boot_state` of an RP2350 image in an A/B pair with try before you buy (ROB-20): `Trial` until it
/// buys, `Confirmed` otherwise.
pub const fn ab_boot_state(trial: TrialState) -> BootState {
    match trial {
        TrialState::Pending => BootState::Trial,
        TrialState::None | TrialState::Bought => BootState::Confirmed,
    }
}

/// `BootControl::confirm` from the runtime's `buy_if_on_trial`: a ROM error, which leaves the image on trial,
/// answers `WrongState(Trial)`.
pub fn ab_confirm<E>(bought: Result<bool, E>) -> Result<(), Error> {
    match bought {
        Ok(_) => Ok(()),
        Err(_) => Err(Error::WrongState(BootState::Trial)),
    }
}

/// `BootControl::revert` on an A/B pair: on trial, a normal reboot (`Reboot::App`, [Some]) gives the image up, as
/// the ROM boots the image that is not on trial; otherwise `WrongState` and no reboot.
pub const fn ab_revert(trial: TrialState) -> (Result<(), Error>, Option<Reboot>) {
    match trial {
        TrialState::Pending => (Ok(()), Some(Reboot::App)),
        TrialState::None | TrialState::Bought => {
            (Err(Error::WrongState(ab_boot_state(trial))), None)
        }
    }
}

/// `UpdateNode::node` of an RP2350 image in an A/B pair: [node] with `Profile::AB(Remap)` (the ROM maps the chosen
/// partition at the start of flash) and the trial's boot state. The ROM stays the updater (`BootTarget::Updater` is
/// BOOTSEL, PICOBOOT writes the other partition).
pub fn ab_node(product: &str, fell_back: bool, trial: TrialState) -> NodeInfo<'_> {
    NodeInfo {
        profile: Profile::AB(SlotSwitch::Remap),
        boot_state: ab_boot_state(trial),
        ..node(product, fell_back)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn in_place() {
        assert_eq!(boot_state(), BootState::Confirmed);
        assert!(confirm().is_ok());
        assert!(matches!(revert(), Err(Error::Unsupported)));
        assert_eq!(reboot_target(BootTarget::Updater), Reboot::Rom);
        assert_eq!(reboot_target(BootTarget::App), Reboot::App);
    }

    #[test]
    fn node_info() {
        let n = node("Nucleo G0B1RE", false);
        assert_eq!(n.profile, Profile::InPlace);
        assert_eq!(n.role, Role::App);
        assert_eq!(n.boot_state, BootState::Confirmed);
        assert_eq!(*n.product, "Nucleo G0B1RE");
        assert_eq!(n.last_result.outcome, Outcome::Nothing);
        assert!(n.offers.boot_control && !n.offers.stage && !n.offers.inventory);
        assert_eq!(node("x", true).last_result.outcome, Outcome::Recovery);
        // too long: cut at a character boundary within the limit
        let long = "ä".repeat(20);
        let n = node(&long, false);
        assert_eq!(n.product.len(), usize::from(ww_dfu::MAX_PRODUCT_LEN.get()));
        let long = format!("a{}", "ä".repeat(20));
        assert_eq!(
            node(&long, false).product.len(),
            usize::from(ww_dfu::MAX_PRODUCT_LEN.get()) - 1
        );
    }

    #[test]
    fn ab_with_try_before_you_buy() {
        assert_eq!(ab_boot_state(TrialState::Pending), BootState::Trial);
        assert_eq!(ab_boot_state(TrialState::None), BootState::Confirmed);
        assert_eq!(ab_boot_state(TrialState::Bought), BootState::Confirmed);
        assert!(ab_confirm::<i32>(Ok(true)).is_ok());
        assert!(ab_confirm::<i32>(Ok(false)).is_ok());
        assert!(matches!(
            ab_confirm(Err(-4)),
            Err(Error::WrongState(BootState::Trial))
        ));
        assert!(matches!(
            ab_revert(TrialState::Pending),
            (Ok(()), Some(Reboot::App))
        ));
        assert!(matches!(
            ab_revert(TrialState::Bought),
            (Err(Error::WrongState(BootState::Confirmed)), None)
        ));
        let n = ab_node("truekeys", false, TrialState::Pending);
        assert_eq!(n.profile, Profile::AB(SlotSwitch::Remap));
        assert_eq!(n.boot_state, BootState::Trial);
        assert_eq!(*n.product, "truekeys");
    }
}
