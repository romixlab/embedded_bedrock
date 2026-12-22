//! The packet interface of an endpoint as the classes ([crate::ww], [crate::ncm], [crate::acm]) use it, so a class is
//! written once for every buffering and is tested on endpoints without a peripheral.

use core::future::Future;

use crate::v4::{BulkIn, BulkOut, EndpointError, InterruptIn, Regs};

/// A bulk or interrupt IN endpoint a class writes packets to.
pub trait PacketIn {
    type Error;
    /// The error a write that timed out gives.
    fn timed_out() -> Self::Error;
    fn max_packet(&self) -> u16;
    /// Hands one packet to the peripheral; an empty one is a zero-length packet.
    fn write(&mut self, data: &[u8]) -> impl Future<Output = Result<(), Self::Error>>;
    /// Completes when the host has configured the endpoint's interface setting.
    fn wait_enabled(&mut self) -> impl Future<Output = ()>;
}

/// A bulk OUT endpoint a class reads packets from.
pub trait PacketOut {
    type Error;
    fn max_packet(&self) -> u16;
    /// Reads one packet; `buf` holds [PacketOut::max_packet] bytes at least.
    fn read(&mut self, buf: &mut [u8]) -> impl Future<Output = Result<usize, Self::Error>>;
    /// Completes when the host has configured the endpoint's interface setting.
    fn wait_enabled(&mut self) -> impl Future<Output = ()>;
}

macro_rules! packet_in {
    ($buffering:ty) => {
        impl<R: Regs + Copy, const EP: u8> PacketIn for BulkIn<R, EP, $buffering> {
            type Error = EndpointError;
            fn timed_out() -> EndpointError {
                // as wire_weaver_usb_embassy: a host that stopped reading looks like a disabled endpoint
                EndpointError::Disabled
            }
            fn max_packet(&self) -> u16 {
                BulkIn::max_packet(self)
            }
            fn write(&mut self, data: &[u8]) -> impl Future<Output = Result<(), EndpointError>> {
                BulkIn::<R, EP, $buffering>::write(self, data)
            }
            fn wait_enabled(&mut self) -> impl Future<Output = ()> {
                BulkIn::wait_enabled(self)
            }
        }
    };
}
macro_rules! packet_out {
    ($buffering:ty) => {
        impl<R: Regs + Copy, const EP: u8> PacketOut for BulkOut<R, EP, $buffering> {
            type Error = EndpointError;
            fn max_packet(&self) -> u16 {
                BulkOut::max_packet(self)
            }
            fn read(
                &mut self,
                buf: &mut [u8],
            ) -> impl Future<Output = Result<usize, EndpointError>> {
                BulkOut::<R, EP, $buffering>::read(self, buf)
            }
            fn wait_enabled(&mut self) -> impl Future<Output = ()> {
                BulkOut::wait_enabled(self)
            }
        }
    };
}
packet_in!(crate::buffer::Single);
packet_in!(crate::buffer::Double);
packet_out!(crate::buffer::Single);
packet_out!(crate::buffer::Double);

impl<R: Regs + Copy, const EP: u8> PacketIn for InterruptIn<R, EP> {
    type Error = EndpointError;
    fn timed_out() -> EndpointError {
        EndpointError::Disabled
    }
    fn max_packet(&self) -> u16 {
        InterruptIn::max_packet(self)
    }
    fn write(&mut self, data: &[u8]) -> impl Future<Output = Result<(), EndpointError>> {
        InterruptIn::write(self, data)
    }
    fn wait_enabled(&mut self) -> impl Future<Output = ()> {
        InterruptIn::wait_enabled(self)
    }
}
