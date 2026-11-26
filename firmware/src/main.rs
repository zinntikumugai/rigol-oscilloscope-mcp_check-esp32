mod gen;
mod http;
mod net;
mod state;

use anyhow::Result;
use esp_idf_svc::eventloop::EspSystemEventLoop;
use esp_idf_svc::hal::cpu::Core;
use esp_idf_svc::hal::delay::FreeRtos;
use esp_idf_svc::hal::gpio::{PinDriver, Pull};
use esp_idf_svc::hal::peripherals::Peripherals;
use esp_idf_svc::hal::task::thread::ThreadSpawnConfiguration;
use esp_idf_svc::nvs::EspDefaultNvsPartition;
use std::sync::{Arc, Mutex};
use std::time::Instant;

fn main() -> Result<()> {
    esp_idf_svc::sys::link_patches();
    esp_idf_svc::log::EspLogger::initialize_default();
    let boot = Instant::now();
    let p = Peripherals::take()?;
    let sysloop = EspSystemEventLoop::take()?;
    let part = EspDefaultNvsPartition::take()?;
    let nvs = net::open_nvs(part.clone())?;

    // Holding BOOT (GPIO0) for 3 s at power-on erases WiFi credentials.
    {
        let boot_btn = PinDriver::input(p.pins.gpio0, Pull::Up)?;
        let mut held_ms = 0;
        while boot_btn.is_low() && held_ms < 3000 {
            FreeRtos::delay_ms(50);
            held_ms += 50;
        }
        if held_ms >= 3000 {
            log::warn!("BOOT held: erasing WiFi credentials");
            net::erase_credentials(&nvs)?;
        }
    }

    let creds = net::load_credentials(&nvs);
    let (mut wifi, info) = net::start(p.modem, sysloop, part, creds)?;
    let is_sta = info.mode == "sta";

    let state = Arc::new(state::State::new());
    let hw = gen::Hw {
        timer: p.ledc.timer0,
        channel: p.ledc.channel0,
        uart: p.uart1,
        spi: p.spi2,
        can: p.can,
        d0: p.pins.gpio1,
        d1: p.pins.gpio2,
        scl: p.pins.gpio4,
        sda: p.pins.gpio5,
        sclk: p.pins.gpio6,
        mosi: p.pins.gpio7,
        cs: p.pins.gpio15,
        can_tx: p.pins.gpio16,
        par: [
            p.pins.gpio8.into(),
            p.pins.gpio9.into(),
            p.pins.gpio10.into(),
            p.pins.gpio11.into(),
            p.pins.gpio12.into(),
            p.pins.gpio13.into(),
            p.pins.gpio14.into(),
            p.pins.gpio17.into(),
        ],
    };
    // Generator on core 1, away from the WiFi stack on core 0, to keep bit-banged timing steady.
    ThreadSpawnConfiguration { name: Some(c"gen"), pin_to_core: Some(Core::Core1), stack_size: 8192, priority: 10, ..Default::default() }.set()?;
    {
        let state = state.clone();
        std::thread::spawn(move || gen::run(hw, state));
    }
    ThreadSpawnConfiguration::default().set()?;

    let _server = http::start(state, info, Arc::new(Mutex::new(nvs)), boot)?;
    let _mdns = start_mdns();
    log::info!("ready");

    loop {
        FreeRtos::delay_ms(5000);
        if is_sta && !wifi.is_connected().unwrap_or(false) {
            log::warn!("WiFi lost, reconnecting");
            let _ = wifi.connect().and_then(|_| wifi.wait_netif_up());
        }
    }
}

fn start_mdns() -> Option<esp_idf_svc::mdns::EspMdns> {
    let mut m = esp_idf_svc::mdns::EspMdns::take().map_err(|e| log::warn!("mDNS unavailable: {e}")).ok()?;
    m.set_hostname(net::HOSTNAME).ok()?;
    m.add_service(None, "_http", "_tcp", 80, &[]).ok()?;
    Some(m)
}
