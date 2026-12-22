//! bedrock_usb's CDC-NCM class on the STM32G0B1: a network interface at 169.254.77.1 that answers ping and sends
//! UDP datagrams to port 7 back, next to a vendor loopback interface, so the host sees a composite device.
//!
//! The address is a link-local one (RFC 3927): a host that finds no DHCP server on the interface takes one in the
//! same 169.254.0.0/16 and reaches it with no setup. Every 10 s the log has the class's counters.
//!
//! Endpoints: loopback EP1 OUT / EP2 IN, NCM data EP5, NCM notifications EP7. Clocks as in `g0b1_loopback`.
//!
//! Run on a board: `cargo run --release` in this directory (probe-rs, flip-link), then `ping 169.254.77.1`.

#![no_std]
#![no_main]

use bedrock_usb::buffer::{Double, Single};
use bedrock_usb::control::Handler;
use bedrock_usb::desc::{
    Device, Endpoint, Function, Interface, Item, MsOs20, MsOsFeature, RegValue, STRING_SERIAL, Str,
    WINDOWS_10,
};
use bedrock_usb::v4::embassy::InterruptHandler;
use bedrock_usb::v4::{BulkIn, BulkOut, Driver, InterruptIn, Mmio};
use bedrock_usb::{Buffering, Usb, ncm};
use defmt::{info, unwrap, warn};
use embassy_executor::Spawner;
use embassy_net::udp::{PacketMetadata, UdpSocket};
use embassy_net::{Ipv4Address, Ipv4Cidr, StackResources, StaticConfigV4};
use embassy_stm32::rcc::{
    AHBPrescaler, APBPrescaler, Hsi, Hsi48Config, HsiSysDiv, Pll, PllMul, PllPreDiv, PllRDiv,
    PllSource, Sysclk, mux,
};
use embassy_stm32::{bind_interrupts, peripherals};
use embassy_time::Timer;
use static_cell::StaticCell;
use {defmt_rtt as _, panic_probe as _};

/// HCLK, which the driver's short waits (tSTARTUP, ES0548 2.16.1) count in.
const HCLK_HZ: u32 = 64_000_000;

const ADDRESS: Ipv4Cidr = Ipv4Cidr::new(Ipv4Address::new(169, 254, 77, 1), 16);

/// The echo service's port (RFC 862).
const ECHO_PORT: u16 = 7;
/// The largest datagram echoed: a frame's worth, 1500 less the IPv4 and UDP headers.
const ECHO_LEN: usize = 1472;

const LOOPBACK_OUT: u8 = 1;
const LOOPBACK_IN: u8 = 2;
const NCM_DATA: u8 = 5;
const NCM_NOTIFY: u8 = 7;

const DEVICE: Device = Device {
    manufacturer: Str::Const("embedded_bedrock"),
    product: Str::Const("bedrock_usb NCM"),
    serial: Str::Runtime,
    ms_os_20: Some(MsOs20 {
        vendor_code: 0x01,
        windows_version: WINDOWS_10,
        // WINUSB is the loopback function's alone: Windows gives the NCM one to its network driver
        device: &[],
    }),
    functions: &[
        Function {
            interfaces: &[Interface {
                string: Str::Const("loopback"),
                items: &[
                    Item::Endpoint(Endpoint::bulk_out(LOOPBACK_OUT, 64, Buffering::Double)),
                    Item::Endpoint(Endpoint::bulk_in(LOOPBACK_IN, 64, Buffering::Double)),
                ],
                ..Interface::vendor()
            }],
            ms_os: &[
                MsOsFeature::CompatibleId {
                    id: "WINUSB",
                    sub_id: "",
                },
                // the interface GUID host software opens the device by; this one is the example's own
                MsOsFeature::Registry {
                    name: "DeviceInterfaceGUIDs",
                    value: RegValue::MultiSz(&["{0B0E3A5C-6C0B-4E0E-9A53-7D1C5E2F8B14}"]),
                },
            ],
            ..Function::vendor()
        },
        bedrock_usb::ncm_function! {
            data: NCM_DATA, notify: NCM_NOTIFY, max_packet: 64, notify_packet: 16
        },
    ],
    // the test VID / PID of embassy's examples
    ..Device::new(0xc0de, 0xcafe)
};
bedrock_usb::descriptors!(Desc = DEVICE);
bedrock_usb::state!(static USB_STATE: Desc);

/// Two blocks from the host and two frames to it: 7.2 KiB.
type Net = ncm::State<2048, 2, 2>;
type NetRunner = ncm::Runner<2048, 2, 2>;
type NetDevice = ncm::Device<2048, 2, 2>;
static NET: Net = Net::new();

bind_interrupts!(struct Irqs {
    USB_UCPD1_2 => InterruptHandler<peripherals::USB>;
});

/// The serial number string.
struct Serial {
    hex: [u8; 24],
}

impl Serial {
    fn from_uid(uid: &[u8; 12]) -> Self {
        const DIGITS: &[u8; 16] = b"0123456789ABCDEF";
        let mut hex = [0u8; 24];
        for (i, b) in uid.iter().enumerate() {
            hex[2 * i] = DIGITS[(b >> 4) as usize];
            hex[2 * i + 1] = DIGITS[(b & 0xf) as usize];
        }
        Serial { hex }
    }
}

impl Handler for Serial {
    fn string(&self, index: u8) -> Option<&str> {
        (index == STRING_SERIAL).then(|| core::str::from_utf8(&self.hex).unwrap_or("0"))
    }
}

/// FNV-1a over the UID: chips of one wafer differ in few of its bits.
fn uid_hash(uid: &[u8; 12]) -> u32 {
    uid.iter().fold(0x811c_9dc5, |h, b| {
        (h ^ u32::from(*b)).wrapping_mul(0x0100_0193)
    })
}

/// The MAC addresses of the two ends: locally administered (0x02 in the first byte), the same after every reset.
fn mac_addresses(uid: &[u8; 12]) -> ([u8; 6], [u8; 6]) {
    let [a, b, c, d] = uid_hash(uid).to_be_bytes();
    ([0x02, 0x00, a, b, c, d], [0x02, 0x01, a, b, c, d])
}

type UsbDevice = Usb<Desc, Driver<Desc, Mmio>, (ncm::Control, Serial)>;

#[embassy_executor::task]
async fn usb_task(usb: &'static mut UsbDevice) -> ! {
    usb.run().await
}

#[embassy_executor::task]
async fn ncm_task(
    runner: NetRunner,
    out: BulkOut<Mmio, NCM_DATA, Single>,
    inp: BulkIn<Mmio, NCM_DATA, Single>,
    notify: InterruptIn<Mmio, NCM_NOTIFY>,
) -> ! {
    runner.run(out, inp, notify).await
}

#[embassy_executor::task]
async fn net_task(runner: &'static mut embassy_net::Runner<'static, NetDevice>) -> ! {
    runner.run().await
}

#[embassy_executor::task]
async fn udp_echo(stack: embassy_net::Stack<'static>) -> ! {
    static RX: StaticCell<[u8; ECHO_LEN]> = StaticCell::new();
    static TX: StaticCell<[u8; ECHO_LEN]> = StaticCell::new();
    static BUF: StaticCell<[u8; ECHO_LEN]> = StaticCell::new();
    let mut rx_meta = [PacketMetadata::EMPTY; 2];
    let mut tx_meta = [PacketMetadata::EMPTY; 2];
    let mut socket = UdpSocket::new(
        stack,
        &mut rx_meta,
        RX.init_with(|| [0; ECHO_LEN]),
        &mut tx_meta,
        TX.init_with(|| [0; ECHO_LEN]),
    );
    unwrap!(socket.bind(ECHO_PORT));
    let buf = BUF.init_with(|| [0; ECHO_LEN]);
    loop {
        // neither fails for good: a datagram too long for the buffer or a peer without a route is dropped
        if let Ok((len, peer)) = socket.recv_from(buf).await
            && let Err(e) = socket.send_to(&buf[..len], peer).await
        {
            warn!("udp echo: {}", e);
        }
    }
}

#[embassy_executor::task]
async fn loopback(
    mut out: BulkOut<Mmio, LOOPBACK_OUT, Double>,
    mut inp: BulkIn<Mmio, LOOPBACK_IN, Double>,
) -> ! {
    let mut buf = [0u8; 64];
    loop {
        out.wait_enabled().await;
        while let Ok(n) = out.read(&mut buf).await {
            if inp.write(&buf[..n]).await.is_err() {
                break;
            }
        }
    }
}

#[embassy_executor::main]
async fn main(spawner: Spawner) {
    let mut config = embassy_stm32::Config::default();
    // SYSCLK 64 MHz: HSI16 / 1 * 8 = 128 MHz VCO, / 2; AHB and APB undivided (R10: APB at least 12 MHz)
    config.rcc.hsi = Some(Hsi {
        sys_div: HsiSysDiv::DIV1,
    });
    config.rcc.pll = Some(Pll {
        source: PllSource::HSI,
        prediv: PllPreDiv::DIV1,
        mul: PllMul::MUL8,
        divp: None,
        divq: None,
        divr: Some(PllRDiv::DIV2),
    });
    config.rcc.sys = Sysclk::PLL1_R;
    config.rcc.ahb_pre = AHBPrescaler::DIV1;
    config.rcc.apb1_pre = APBPrescaler::DIV1;
    // USB from HSI48, trimmed by the CRS from the host's SOF
    config.rcc.hsi48 = Some(Hsi48Config {
        sync_from_usb: true,
    });
    config.rcc.mux.usbsel = mux::Usbsel::HSI48;
    let p = embassy_stm32::init(config);
    info!("g0b1_ncm");

    let uid = embassy_stm32::uid::uid();
    let (mac, host_mac) = mac_addresses(&uid);
    let (control, ncm_runner, device) = NET.split::<Desc>(mac, host_mac);

    let driver = bedrock_usb::v4::embassy::new::<Desc, _, _>(
        p.USB, Irqs, p.PA12, p.PA11, &USB_STATE, HCLK_HZ,
    );
    let ncm_out = driver.bulk_out::<NCM_DATA, Single>();
    let ncm_in = driver.bulk_in::<NCM_DATA, Single>();
    let ncm_notify = driver.interrupt_in::<NCM_NOTIFY>();
    let out = driver.bulk_out::<LOOPBACK_OUT, Double>();
    let inp = driver.bulk_in::<LOOPBACK_IN, Double>();
    driver.connect();

    static USB: StaticCell<UsbDevice> = StaticCell::new();
    let usb = USB.init(Usb::new(driver, (control, Serial::from_uid(&uid))));

    static RESOURCES: StaticCell<StackResources<1>> = StaticCell::new();
    static NET_RUNNER: StaticCell<embassy_net::Runner<'static, NetDevice>> = StaticCell::new();
    let config = embassy_net::Config::ipv4_static(StaticConfigV4 {
        address: ADDRESS,
        gateway: None,
        dns_servers: Default::default(),
    });
    // the seed picks port and sequence numbers, which nothing here uses
    let seed = u64::from(uid_hash(&uid));
    let (stack, net_runner) = embassy_net::new(
        device,
        config,
        RESOURCES.init_with(StackResources::new),
        seed,
    );

    spawner.spawn(usb_task(usb).unwrap());
    spawner.spawn(ncm_task(ncm_runner, ncm_out, ncm_in, ncm_notify).unwrap());
    spawner.spawn(net_task(NET_RUNNER.init(net_runner)).unwrap());
    spawner.spawn(udp_echo(stack).unwrap());
    spawner.spawn(loopback(out, inp).unwrap());

    loop {
        Timer::after_secs(10).await;
        info!("link {}, {}", stack.is_link_up(), NET.stats());
    }
}
