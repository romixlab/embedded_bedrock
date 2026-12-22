//! The class requests of an NCM function (NCM 1.0 §6.2) and the host's use of its data interface.

use super::ntb::MAX_DATAGRAMS;
use super::{INTERFACE_DATA_ON, Ids, NTB_IN_MAX, Shared};
use crate::control::{Handler, InResponse, OutResponse};
use crate::{RequestKind, Setup};

const SET_ETHERNET_PACKET_FILTER: u8 = 0x43;
const GET_NTB_PARAMETERS: u8 = 0x80;
const GET_NTB_INPUT_SIZE: u8 = 0x85;
const SET_NTB_INPUT_SIZE: u8 = 0x86;

/// Length of the NTB parameter structure (NCM 1.0 Table 6-3).
const NTB_PARAMETERS_LEN: usize = 28;

/// The NCM function's part of endpoint 0, to put in the firmware's [Handler] tuple: the class requests, the host's
/// MAC address string, and the data interface's alternate setting, which starts and ends a session.
pub struct Control {
    pub(super) shared: &'static Shared,
    pub(super) ids: Ids,
    pub(super) ntb_out_max: u16,
    /// The host's MAC address as `iMACAddress` has it: 12 upper-case hex digits (ECM 1.2 Table 3).
    pub(super) host_mac: [u8; 12],
}

pub(super) const fn mac_string(mac: [u8; 6]) -> [u8; 12] {
    const DIGITS: &[u8; 16] = b"0123456789ABCDEF";
    let mut s = [0; 12];
    let mut i = 0;
    while i < 6 {
        s[2 * i] = DIGITS[(mac[i] >> 4) as usize];
        s[2 * i + 1] = DIGITS[(mac[i] & 0xf) as usize];
        i += 1;
    }
    s
}

/// The NTB parameter structure (NCM 1.0 Table 6-3): 16-bit blocks only, tables and datagrams aligned to 4.
fn ntb_parameters(ntb_out_max: u16) -> [u8; NTB_PARAMETERS_LEN] {
    let mut p = [0; NTB_PARAMETERS_LEN];
    let fields: [(usize, u16); 9] = [
        (0, NTB_PARAMETERS_LEN as u16),
        (2, 1),                     // bmNtbFormatsSupported: NTB-16
        (4, NTB_IN_MAX),            // dwNtbInMaxSize
        (8, 4),                     // wNdpInDivisor, remainder 0
        (12, 4),                    // wNdpInAlignment
        (16, ntb_out_max),          // dwNtbOutMaxSize
        (20, 4),                    // wNdpOutDivisor, remainder 0
        (24, 4),                    // wNdpOutAlignment
        (26, MAX_DATAGRAMS as u16), // wNtbOutMaxDatagrams
    ];
    for (at, v) in fields {
        p[at..at + 2].copy_from_slice(&v.to_le_bytes());
    }
    p
}

fn answer(buf: &mut [u8], data: &[u8]) -> InResponse {
    match buf.get_mut(..data.len()) {
        Some(b) => {
            b.copy_from_slice(data);
            InResponse::Data(data.len())
        }
        None => InResponse::Reject,
    }
}

impl Control {
    fn is_ours(&self, setup: &Setup) -> bool {
        setup.kind() == RequestKind::Class
            && setup.recipient() == crate::Recipient::Interface
            && setup.index == self.ids.communication as u16
    }
}

impl Handler for Control {
    fn reset(&mut self) {
        self.shared.set_link(false);
    }

    fn configured(&mut self, _configured: bool) {
        // SET_CONFIGURATION puts the data interface back in setting 0, which has no endpoints
        self.shared.set_link(false);
    }

    fn set_alternate_setting(&mut self, interface: u8, alt: u8) {
        if interface == self.ids.data {
            self.shared.set_link(alt == INTERFACE_DATA_ON);
        }
    }

    fn control_in(&mut self, setup: &Setup, buf: &mut [u8]) -> InResponse {
        if !self.is_ours(setup) {
            return InResponse::Unhandled;
        }
        match setup.request {
            GET_NTB_PARAMETERS => answer(buf, &ntb_parameters(self.ntb_out_max)),
            GET_NTB_INPUT_SIZE => answer(buf, &(NTB_IN_MAX as u32).to_le_bytes()),
            _ => InResponse::Reject,
        }
    }

    fn control_out(&mut self, setup: &Setup, data: &[u8]) -> OutResponse {
        if !self.is_ours(setup) {
            return OutResponse::Unhandled;
        }
        match setup.request {
            // the network stack filters by address itself, so every filter is met
            SET_ETHERNET_PACKET_FILTER => OutResponse::Accept,
            // NTB_IN_MAX is the least a host may ask for (NCM 1.0 §6.2.7) and the most the device offers
            SET_NTB_INPUT_SIZE if data == (NTB_IN_MAX as u32).to_le_bytes() => OutResponse::Accept,
            _ => OutResponse::Reject,
        }
    }

    fn string(&self, index: u8) -> Option<&str> {
        if index != self.ids.mac_string {
            return None;
        }
        core::str::from_utf8(&self.host_mac).ok()
    }
}
