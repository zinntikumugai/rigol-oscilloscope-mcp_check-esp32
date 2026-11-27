//! Signal generator thread. Owns the peripherals; rebuilds drivers on every mode change.
//! Pin numbers must match sigcore::pins (the wiring table served by the API).
use crate::state::State;
use anyhow::{anyhow, Result};
use esp_idf_svc::hal::can::{self, CanDriver, Flags, Frame};
use esp_idf_svc::hal::delay::{Ets, FreeRtos, TickType};
use esp_idf_svc::hal::gpio::*;
use esp_idf_svc::hal::ledc::{config::TimerConfig, LedcDriver, LedcTimerDriver, Resolution, CHANNEL0, TIMER0};
use esp_idf_svc::hal::spi::{self, SpiDeviceDriver, SpiDriver, SPI2};
use esp_idf_svc::hal::uart::{self, UartDriver, UART1};
use esp_idf_svc::hal::units::Hertz;
use sigcore::mode::{LinChecksum, Parity};

use sigcore::{lin, wave, Mode};
use std::sync::Arc;

pub struct Hw {
    pub timer: TIMER0<'static>,
    pub channel: CHANNEL0<'static>,
    pub uart: UART1<'static>,
    pub spi: SPI2<'static>,
    pub can: can::CAN<'static>,
    pub d0: Gpio1<'static>,
    pub d1: Gpio2<'static>,
    /// Dummy RX (unconnected), see sigcore::pins::UART_RX_DUMMY_GPIO
    pub uart_rx: Gpio18<'static>,
    pub scl: Gpio4<'static>,
    pub sda: Gpio5<'static>,
    pub sclk: Gpio6<'static>,
    pub mosi: Gpio7<'static>,
    pub cs: Gpio15<'static>,
    pub can_tx: Gpio16<'static>,
    pub par: [AnyIOPin<'static>; 8],
}

pub fn run(mut hw: Hw, state: Arc<State>) -> ! {
    loop {
        let (mode, gen) = state.current();
        log::info!("generator: mode {} (gen {gen})", mode.name());
        if let Err(e) = run_mode(&mut hw, &mode, &state, gen) {
            log::error!("generator: {e:?}");
            state.set_error(gen, format!("{e:#}"));
        }
        state.mark_applied(gen); // idle / failed init: nothing more to wait for
        // drivers are dropped; detach every signal pin from its peripheral so idle really is idle
        for p in sigcore::pins::all() {
            unsafe { esp_idf_svc::sys::gpio_reset_pin(p.gpio as _) };
        }
        while state.is_current(gen) {
            FreeRtos::delay_ms(20);
        }
    }
}

/// Microsecond sleep: whole milliseconds via the scheduler (1 kHz tick), remainder busy-waited.
fn sleep_us(us: u32) {
    if us >= 1000 {
        FreeRtos::delay_ms(us / 1000);
    }
    Ets::delay_us(us % 1000);
}

/// Counts a frame, then sleeps `ms` in short slices. Returns false once the mode changed.
fn frame_done(state: &State, gen: u32, ms: u32) -> bool {
    state.count(gen);
    let mut left = ms;
    while left > 0 && state.is_current(gen) {
        let step = left.min(20);
        FreeRtos::delay_ms(step);
        left -= step;
    }
    state.is_current(gen)
}

fn uart_driver<'d>(hw: &'d mut Hw, baud: u32, data_bits: u8, parity: Parity, stop_bits: u8) -> Result<UartDriver<'d>> {
    let mut cfg = uart::config::Config::new().baudrate(Hertz(baud)).data_bits(match data_bits {
        5 => uart::config::DataBits::DataBits5,
        6 => uart::config::DataBits::DataBits6,
        7 => uart::config::DataBits::DataBits7,
        _ => uart::config::DataBits::DataBits8,
    });
    cfg = match parity {
        Parity::None => cfg.parity_none(),
        Parity::Even => cfg.parity_even(),
        Parity::Odd => cfg.parity_odd(),
    };
    cfg = cfg.stop_bits(if stop_bits == 2 { uart::config::StopBits::STOP2 } else { uart::config::StopBits::STOP1 });
    // SAFETY: the driver is dropped before the peripheral is used again (run_mode scope).
    // Full driver with a dummy RX pin: UartTxDriver installs with a 0-byte RX buffer and ESP-IDF
    // rejects that with ESP_FAIL (issue #1).
    let (u, tx, rx) = unsafe { (hw.uart.reborrow(), hw.d1.reborrow(), hw.uart_rx.reborrow()) };
    Ok(UartDriver::new(u, tx, rx, None::<AnyInputPin>, None::<AnyOutputPin>, &cfg)?)
}

fn uart_send(tx: &mut UartDriver, mut bytes: &[u8], baud: u32) -> Result<()> {
    // worst case 12 bits/byte (start + 8 + parity + 2 stop), plus margin
    let timeout = TickType::new_millis(bytes.len() as u64 * 12 * 1000 / u64::from(baud) + 100).ticks();
    while !bytes.is_empty() {
        let n = tx.write(bytes)?;
        bytes = &bytes[n..];
    }
    tx.wait_tx_done(timeout)?;
    Ok(())
}

fn run_mode(hw: &mut Hw, mode: &Mode, state: &State, gen: u32) -> Result<()> {
    let payload = mode.payload();
    match mode {
        Mode::Idle => Ok(()),
        Mode::Pwm(p) => {
            let bits = wave::pwm_resolution_bits(p.freq_hz);
            let res = [
                Resolution::Bits1, Resolution::Bits2, Resolution::Bits3, Resolution::Bits4, Resolution::Bits5,
                Resolution::Bits6, Resolution::Bits7, Resolution::Bits8, Resolution::Bits9, Resolution::Bits10,
                Resolution::Bits11, Resolution::Bits12, Resolution::Bits13, Resolution::Bits14,
            ][bits as usize - 1];
            let (t, c, pin) = unsafe { (hw.timer.reborrow(), hw.channel.reborrow(), hw.d0.reborrow()) };
            let timer = LedcTimerDriver::new(t, &TimerConfig::new().frequency(Hertz(p.freq_hz)).resolution(res))?;
            let mut out = LedcDriver::new(c, &timer, pin)?;
            out.set_duty(out.get_max_duty() * u32::from(p.duty_pct) / 100)?;
            state.mark_applied(gen);
            while state.is_current(gen) {
                FreeRtos::delay_ms(50);
            }
            out.disable()?;
            Ok(())
        }
        Mode::Uart(u) => {
            let mut tx = uart_driver(hw, u.baud, u.data_bits, u.parity, u.stop_bits)?;
            state.mark_applied(gen);
            loop {
                uart_send(&mut tx, &payload, u.baud)?;
                if !frame_done(state, gen, u.interval_ms) {
                    return Ok(());
                }
            }
        }
        Mode::Lin(l) => {
            let mut tx = uart_driver(hw, l.baud, 8, Parity::None, 1)?;
            let frame = lin::frame(l.id, l.checksum == LinChecksum::Enhanced, &payload);
            let brk = lin::break_baud(l.baud);
            state.mark_applied(gen);
            loop {
                tx.change_baudrate(Hertz(brk))?;
                uart_send(&mut tx, &[0x00], brk)?; // 13-bit break + ~1.4-bit delimiter
                tx.change_baudrate(Hertz(l.baud))?;
                uart_send(&mut tx, &frame, l.baud)?;
                if !frame_done(state, gen, l.interval_ms) {
                    return Ok(());
                }
            }
        }
        Mode::I2c(i) => {
            let (scl, sda) = unsafe { (hw.scl.reborrow(), hw.sda.reborrow()) };
            let mut scl = PinDriver::input_output_od(scl, Pull::Up)?;
            let mut sda = PinDriver::input_output_od(sda, Pull::Up)?;
            scl.set_high()?;
            sda.set_high()?;
            let steps = wave::i2c_write(i.address, &payload);
            let half_us = 500_000 / i.freq_hz;
            state.mark_applied(gen);
            loop {
                for &(c, d) in &steps {
                    // SDA may only move while SCL is low: SCL falls first, rises last.
                    if !c {
                        scl.set_low()?;
                        sda.set_level(d.into())?;
                    } else {
                        sda.set_level(d.into())?;
                        scl.set_high()?;
                    }
                    sleep_us(half_us);
                }
                if !frame_done(state, gen, i.interval_ms) {
                    return Ok(());
                }
            }
        }
        Mode::Spi(s) => {
            let (bus, sclk, mosi, cs) = unsafe { (hw.spi.reborrow(), hw.sclk.reborrow(), hw.mosi.reborrow(), hw.cs.reborrow()) };
            let driver = SpiDriver::new(bus, sclk, mosi, None::<AnyIOPin>, &spi::config::DriverConfig::new())?;
            let data_mode = [spi::config::MODE_0, spi::config::MODE_1, spi::config::MODE_2, spi::config::MODE_3][s.mode as usize];
            let mut dev = SpiDeviceDriver::new(&driver, Some(cs), &spi::config::Config::new().baudrate(Hertz(s.freq_hz)).data_mode(data_mode))?;
            state.mark_applied(gen);
            loop {
                dev.write(&payload)?;
                if !frame_done(state, gen, s.interval_ms) {
                    return Ok(());
                }
            }
        }
        Mode::Can(c) => {
            let timing = match c.bitrate {
                125_000 => can::config::Timing::B125K,
                250_000 => can::config::Timing::B250K,
                500_000 => can::config::Timing::B500K,
                _ => can::config::Timing::B1M,
            };
            // TX and RX on the same pad: no transceiver, the controller monitors its own bits (ESP-IDF supports this).
            let (p, tx, rx) = unsafe { (hw.can.reborrow(), hw.can_tx.reborrow(), Gpio16::steal()) };
            let mut drv = CanDriver::new(p, tx, rx, &can::config::Config::new().timing(timing).mode(can::config::Mode::NoAck))?;
            drv.start()?;
            let flags = if c.extended { Flags::Extended.into() } else { Default::default() };
            let frame = Frame::new(c.id, flags, &payload).ok_or_else(|| anyhow!("invalid CAN frame"))?;
            state.mark_applied(gen);
            loop {
                drv.transmit(&frame, TickType::new_millis(100).ticks())
                    .map_err(|e| anyhow!("CAN transmit failed ({e}); set the mode again to retry"))?;
                if !frame_done(state, gen, c.interval_ms) {
                    return Ok(());
                }
            }
        }
        Mode::Parallel(p) => {
            let mut clk = PinDriver::output(unsafe { hw.d0.reborrow() })?;
            let mut data = Vec::with_capacity(8);
            for pin in hw.par.iter_mut() {
                data.push(PinDriver::output(unsafe { pin.reborrow() })?);
            }
            let half_us = 500_000 / p.clock_hz;
            let mut value: u8 = 0;
            state.mark_applied(gen);
            while state.is_current(gen) {
                clk.set_low()?;
                for (bit, pin) in data.iter_mut().enumerate() {
                    pin.set_level(((value >> bit) & 1 == 1).into())?;
                }
                sleep_us(half_us);
                clk.set_high()?; // data valid at the rising edge
                sleep_us(half_us);
                state.count(gen);
                value = value.wrapping_add(1);
            }
            Ok(())
        }
    }
}
