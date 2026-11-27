//! What the device is doing right now, phrased for both humans and an AI driving the scope.
use crate::mode::{LinChecksum, Mode, Parity};
use crate::pins::{self, Pin};
use crate::wifi::WifiInfo;
use crate::lin;
use serde::Serialize;
use serde_json::{json, Value};

pub const LA_NOTE: &str = "Call the `setup` tools in order first: configure_logic_analyzer enables D0-D15 with both pod thresholds at \
1.65 V (3.3 V logic), then a timebase that fits one frame and an edge trigger on the frame start. Then `tool` with `args`, then `then`.";

#[derive(Debug, Clone, Serialize)]
pub struct Status {
    pub mode: &'static str,
    pub running: bool,
    pub params: Value,
    pub description: String,
    pub pins: Vec<Pin>,
    pub expected: Value,
    pub scope_hint: Value,
    /// True once the generator has switched its drivers to this mode.
    pub applied: bool,
    pub frames_sent: u64,
    /// Last generator error (driver init failure etc.); null when healthy.
    pub last_error: Option<String>,
    pub uptime_s: u64,
    pub wifi: WifiInfo,
    pub version: &'static str,
}

impl Status {
    pub fn new(mode: &Mode, frames_sent: u64, last_error: Option<String>, applied: bool, uptime_s: u64, wifi: WifiInfo) -> Self {
        let tagged = serde_json::to_value(mode).unwrap_or(Value::Null);
        Self {
            mode: mode.name(),
            running: applied && *mode != Mode::Idle && last_error.is_none(),
            params: tagged.get("params").cloned().unwrap_or(json!({})),
            description: describe(mode),
            pins: pins_for(mode),
            expected: expected(mode),
            scope_hint: scope_hint(mode),
            applied,
            frames_sent,
            last_error,
            uptime_s,
            wifi,
            version: env!("CARGO_PKG_VERSION"),
        }
    }
}

pub fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02X}")).collect::<Vec<_>>().join(" ")
}

fn parity_char(p: Parity) -> char {
    match p {
        Parity::None => 'N',
        Parity::Even => 'E',
        Parity::Odd => 'O',
    }
}

pub fn pins_for(mode: &Mode) -> Vec<Pin> {
    match mode {
        Mode::Idle => vec![],
        Mode::Pwm(_) => vec![pins::PWM_CLK],
        Mode::Uart(_) | Mode::Lin(_) => vec![pins::UART_TX],
        Mode::I2c(_) => vec![pins::I2C_SCL, pins::I2C_SDA],
        Mode::Spi(_) => vec![pins::SPI_SCLK, pins::SPI_MOSI, pins::SPI_CS],
        Mode::Can(_) => vec![pins::CAN_TX],
        Mode::Parallel(_) => {
            let mut v = vec![pins::PWM_CLK];
            v.extend(pins::PAR_DATA);
            v
        }
    }
}

pub fn describe(mode: &Mode) -> String {
    let n = mode.payload().len();
    match mode {
        Mode::Idle => "No output. Signal pins are released (inputs with weak pull-up, read as high).".into(),
        Mode::Pwm(p) => format!("Square wave {} Hz, {}% duty on D0 (GPIO1).", p.freq_hz, p.duty_pct),
        Mode::Uart(u) => format!(
            "UART {} baud {}{}{}, LSB first, idle high, TX on D1 (GPIO2). Sends {n} bytes, then a {} ms gap.",
            u.baud, u.data_bits, parity_char(u.parity), u.stop_bits, u.interval_ms
        ),
        Mode::I2c(i) => format!(
            "I2C write to 7-bit address 0x{:02X} at {} Hz on SCL=D2 (GPIO4) / SDA=D3 (GPIO5), bit-banged: \
             START, address byte 0x{:02X} (W), {n} data bytes, STOP, then a {} ms gap. No slave attached, so every ACK slot is NACK.",
            i.address, i.freq_hz, i.address << 1, i.interval_ms
        ),
        Mode::Spi(s) => format!(
            "SPI mode {} at {} Hz, MSB first, 8-bit words: CS=D6 (GPIO15) low, {n} bytes on MOSI=D5 (GPIO7), CS high; SCLK=D4 (GPIO6). Then a {} ms gap.",
            s.mode, s.freq_hz, s.interval_ms
        ),
        Mode::Can(c) => format!(
            "CAN 2.0{} data frame id 0x{:X}, DLC {n} at {} bit/s, logic-level TX on D7 (GPIO16), no transceiver \
             (the controller reads its own TX back on the same pin). Sent without ACK (self-test mode), then a {} ms gap.",
            if c.extended { "B extended" } else { "A standard" }, c.id, c.bitrate, c.interval_ms
        ),
        Mode::Lin(l) => format!(
            "LIN {} baud on D1 (GPIO2), logic level, no transceiver: break, sync 0x55, PID 0x{:02X} (id 0x{:02X}), {n} data bytes, {} checksum (classic for ids 0x3C/0x3D), then a {} ms gap.",
            l.baud, lin::pid(l.id), l.id, if l.checksum == LinChecksum::Enhanced { "enhanced" } else { "classic" }, l.interval_ms
        ),
        Mode::Parallel(p) => format!(
            "8-bit counter 0x00..0xFF on D8-D15 (D8 = bit0), clock on D0 (GPIO1) at {} Hz; data is stable at the CLK rising edge.",
            p.clock_hz
        ),
    }
}

pub fn expected(mode: &Mode) -> Value {
    let b = mode.payload();
    match mode {
        Mode::Idle => Value::Null,
        Mode::Pwm(p) => json!({"frequency_hz": p.freq_hz, "duty_ratio": p.duty_pct as f64 / 100.0, "period_s": 1.0 / p.freq_hz as f64}),
        Mode::Uart(_) => json!({"bytes_hex": hex(&b), "ascii": String::from_utf8_lossy(&b)}),
        Mode::I2c(i) => json!({
            "address_7bit": format!("0x{:02X}", i.address), "address_byte": format!("0x{:02X}", i.address << 1),
            "rw": "write", "bytes_hex": hex(&b), "ack": "NACK on every byte (no slave)"
        }),
        Mode::Spi(_) => json!({"mosi_hex": hex(&b)}),
        Mode::Can(c) => json!({"id": format!("0x{:X}", c.id), "extended": c.extended, "dlc": b.len(), "data_hex": hex(&b), "ack": "missing (no other node)"}),
        Mode::Lin(l) => {
            let f = lin::frame(l.id, l.checksum == LinChecksum::Enhanced, &b);
            json!({"id": format!("0x{:02X}", l.id), "pid": format!("0x{:02X}", f[1]), "data_hex": hex(&b),
                   "checksum": format!("0x{:02X}", f[f.len() - 1]), "frame_hex": hex(&f)})
        }
        Mode::Parallel(_) => json!({"sequence": "00 01 02 ... FF, then repeats", "bit_order": "D8=bit0 .. D15=bit7"}),
    }
}

/// Smallest 1-2-5 series value >= `ns`, in seconds. Parsed from a decimal literal so the JSON has no float noise.
pub fn nice_scale_ns(ns: u64) -> f64 {
    for exp in -9i32..=2 {
        for m in [1u64, 2, 5] {
            if m * 10u64.pow((exp + 9) as u32) >= ns {
                return format!("{m}e{exp}").parse().unwrap();
            }
        }
    }
    500.0
}

/// rigol-oscilloscope-mcp calls that make one frame visible: LA on, timebase, edge trigger.
fn setup(mode: &Mode) -> Value {
    let per_div_ns = match mode {
        Mode::Pwm(p) => 500_000_000 / u64::from(p.freq_hz), // two divisions per period
        Mode::Parallel(p) => 1_000_000_000 / u64::from(p.clock_hz), // one value per division
        _ => mode.frame_us() * 1000 / 4, // frame spans ~4 of the 10 divisions
    };
    let (source, slope) = match mode {
        Mode::Uart(_) | Mode::Lin(_) => ("D1", "falling"), // start bit / break
        Mode::I2c(_) => ("D3", "falling"),                 // SDA falls at START
        Mode::Spi(_) => ("D6", "falling"),                 // CS asserted
        Mode::Can(_) => ("D7", "falling"),                 // SOF
        _ => ("D0", "rising"),
    };
    let pod = json!({"enabled": true, "threshold_v": 1.65});
    json!([
        {"tool": "configure_logic_analyzer", "args": {"enabled": true, "pods": {"1": pod, "2": pod}}},
        {"tool": "configure_timebase", "args": {"scale_s_per_div": nice_scale_ns(per_div_ns)}},
        {"tool": "configure_trigger", "args": {"type": "edge", "source": source, "slope": slope, "sweep_mode": "normal"}}
    ])
}

/// Arguments for the rigol-oscilloscope-mcp tools that decode/measure this output.
pub fn scope_hint(mode: &Mode) -> Value {
    let mut hint = scope_tool(mode);
    if let Some(obj) = hint.as_object_mut() {
        obj.insert("setup".into(), setup(mode));
    }
    hint
}

fn scope_tool(mode: &Mode) -> Value {
    let decode = |protocol: &str, settings: Value| {
        json!({"tool": "configure_decode", "args": {"protocol": protocol, "bus": 1, "enabled": true, "event_table": true,
               "data_format": "hex", "settings": settings}, "then": "get_decode_result", "note": LA_NOTE})
    };
    match mode {
        Mode::Idle => Value::Null,
        Mode::Pwm(_) => json!({"tool": "measure", "args": {"channel": "D0", "measurements": ["frequency", "duty"]}, "note": LA_NOTE}),
        Mode::Uart(u) => decode("uart", json!({"tx_source": "D1", "rx_source": "off", "baud_bps": u.baud, "data_bits": u.data_bits,
            "parity": u.parity, "stop_bits": u.stop_bits, "endian": "lsb", "polarity": "positive"})),
        Mode::I2c(_) => decode("i2c", json!({"scl_source": "D2", "sda_source": "D3", "address_bits": 7})),
        Mode::Spi(s) => {
            let sample_rising = s.mode == 0 || s.mode == 3;
            decode("spi", json!({"clk_source": "D4", "clk_slope": if sample_rising {"rising"} else {"falling"}, "mosi_source": "D5",
                "miso_source": "off", "cs_source": "D6", "cs_polarity": "low", "frame_mode": "cs", "data_bits": 8, "endian": "msb", "polarity": "high"}))
        }
        Mode::Can(c) => decode("can", json!({"source": "D7", "signal_type": "tx", "baud_bps": c.bitrate, "sample_point_percent": 80})),
        Mode::Lin(l) => decode("lin", json!({"source": "D1", "baud_bps": l.baud, "parity_enabled": true,
            "standard": if l.checksum == LinChecksum::Enhanced {"v2x"} else {"v1x"}})),
        Mode::Parallel(_) => decode("parallel", json!({"clk_source": "D0", "clk_slope": "rising",
            // MHO98: endian=msb makes the last-named channel the MSB (issue #2), so D15 = bit7
            "bus": "d8_d15", "endian": "msb", "polarity": "positive"})),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mode::*;

    fn wifi() -> WifiInfo {
        WifiInfo { mode: "sta", ssid: "lab".into(), ip: "192.0.2.10".into() }
    }

    #[test]
    fn idle_status() {
        let s = Status::new(&Mode::Idle, 0, None, true, 5, wifi());
        assert_eq!(s.mode, "idle");
        assert!(!s.running);
        assert!(s.pins.is_empty());
        assert_eq!(s.expected, Value::Null);
    }

    #[test]
    fn uart_status_matches_payload() {
        let m = Mode::from_json(br#"{"mode":"uart","params":{"baud":9600,"parity":"even"}}"#).unwrap();
        let s = Status::new(&m, 42, None, true, 1, wifi());
        assert!(s.running);
        assert_eq!(s.frames_sent, 42);
        assert_eq!(s.params["baud"], 9600);
        assert!(s.description.contains("9600 baud 8E1"), "{}", s.description);
        assert_eq!(s.expected["bytes_hex"], "48 45 4C 4C 4F 0A");
        assert_eq!(s.scope_hint["args"]["settings"]["baud_bps"], 9600);
        assert_eq!(s.scope_hint["args"]["settings"]["parity"], "even");
        assert_eq!(s.scope_hint["args"]["settings"]["tx_source"], "D1");
        assert_eq!(s.pins[0].gpio, 2);
    }

    #[test]
    fn not_running_until_generator_applied_mode() {
        let s = Status::new(&Mode::Pwm(Pwm::default()), 0, None, false, 1, wifi());
        assert!(!s.running);
        assert!(!s.applied);
    }

    #[test]
    fn error_means_not_running() {
        let s = Status::new(&Mode::Pwm(Pwm::default()), 0, Some("ledc init failed".into()), true, 1, wifi());
        assert!(!s.running);
    }

    #[test]
    fn lin_expected_frame() {
        let m = Mode::Lin(Lin::default());
        let e = expected(&m);
        assert_eq!(e["pid"], "0x50");
        assert_eq!(e["checksum"], "0xA5");
        assert_eq!(e["frame_hex"], "55 50 01 02 03 04 A5");
        assert_eq!(scope_hint(&m)["args"]["settings"]["standard"], "v2x");
    }

    #[test]
    fn spi_clock_slope_by_mode() {
        for (mode, slope) in [(0, "rising"), (1, "falling"), (2, "falling"), (3, "rising")] {
            let m = Mode::Spi(Spi { mode, ..Spi::default() });
            assert_eq!(scope_hint(&m)["args"]["settings"]["clk_slope"], slope, "mode {mode}");
        }
    }

    fn scale(m: &Mode) -> f64 {
        scope_hint(m)["setup"][1]["args"]["scale_s_per_div"].as_f64().unwrap()
    }

    #[test]
    fn nice_scale_rounds_up_to_1_2_5() {
        assert_eq!(nice_scale_ns(1_000), 1e-6);
        assert_eq!(nice_scale_ns(3_000), 5e-6);
        assert_eq!(nice_scale_ns(8_000), 1e-5);
        assert_eq!(nice_scale_ns(117_500), 2e-4);
        assert_eq!(nice_scale_ns(7_000_000), 1e-2);
        assert_eq!(serde_json::to_string(&json!(nice_scale_ns(8_000))).unwrap(), "0.00001"); // no float noise
    }

    #[test]
    fn setup_enables_la_then_timebase_then_trigger() {
        for (name, src, slope) in [
            ("pwm", "D0", "rising"), ("uart", "D1", "falling"), ("i2c", "D3", "falling"), ("spi", "D6", "falling"),
            ("can", "D7", "falling"), ("lin", "D1", "falling"), ("parallel", "D0", "rising"),
        ] {
            let m = Mode::from_json(format!(r#"{{"mode":"{name}"}}"#).as_bytes()).unwrap();
            let setup = &scope_hint(&m)["setup"];
            assert_eq!(setup[0]["tool"], "configure_logic_analyzer", "{name}");
            assert_eq!(setup[0]["args"]["enabled"], true);
            for pod in ["1", "2"] {
                assert_eq!(setup[0]["args"]["pods"][pod]["threshold_v"], 1.65);
            }
            assert_eq!(setup[1]["tool"], "configure_timebase", "{name}");
            assert_eq!(setup[2]["tool"], "configure_trigger", "{name}");
            assert_eq!(setup[2]["args"]["type"], "edge");
            assert_eq!(setup[2]["args"]["source"], src, "{name}");
            assert_eq!(setup[2]["args"]["slope"], slope, "{name}");
            // one frame fits on the 10-division screen
            assert!(scale(&m) * 10.0 * 1e6 >= m.frame_us() as f64, "{name}");
        }
        assert!(scope_hint(&Mode::Idle).is_null());
        assert!(LA_NOTE.contains("configure_logic_analyzer"));
    }

    #[test]
    fn default_timebases_match_mho98_measurements() {
        // measured on the MHO98 (issue #3): spi 10 us, i2c 200 us, parallel 1 ms per div
        assert_eq!(scale(&Mode::Spi(Spi::default())), 1e-5);
        assert_eq!(scale(&Mode::I2c(I2c::default())), 2e-4);
        assert_eq!(scale(&Mode::Parallel(Parallel::default())), 1e-3);
        assert_eq!(scale(&Mode::Pwm(Pwm::default())), 5e-4);
    }

    #[test]
    fn timebase_follows_params() {
        let fast = scale(&Mode::Uart(Uart::default()));
        let slow = scale(&Mode::Uart(Uart { baud: 9600, ..Uart::default() }));
        assert!(slow > fast);
        assert_eq!(scale(&Mode::Parallel(Parallel { clock_hz: 100 })), 1e-2);
    }

    #[test]
    fn parallel_hint_makes_d15_the_msb() {
        // MHO98 (measured, issue #2): endian=msb weights the *last*-named channel as MSB,
        // so d15_d8+msb decodes bit-reversed. d8_d15+msb gives D15 = bit7.
        let s = &scope_hint(&Mode::Parallel(Parallel::default()))["args"]["settings"];
        assert_eq!(s["bus"], "d8_d15");
        assert_eq!(s["endian"], "msb");
    }

    #[test]
    fn every_mode_has_pins_and_hint() {
        for name in MODES.iter().filter(|n| **n != "idle") {
            let m = Mode::from_json(format!(r#"{{"mode":"{name}"}}"#).as_bytes()).unwrap();
            assert!(!pins_for(&m).is_empty(), "{name}");
            assert!(scope_hint(&m).is_object(), "{name}");
            assert!(expected(&m).is_object(), "{name}");
        }
    }
}
