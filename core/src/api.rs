//! Self-description served at GET /api so an AI can discover everything without docs.
use crate::mode::*;
use crate::pins;
use serde_json::{json, Value};

pub fn describe() -> Value {
    json!({
        "name": "rigol-check signal generator (ESP32-S3)",
        "purpose": "Emits known test signals for verifying a RIGOL MHO98 logic analyzer and protocol decoder via rigol-oscilloscope-mcp. \
                    Exactly one mode runs at a time. GET /api/status tells what is on the wire now, the exact expected bytes, \
                    and ready-made rigol-oscilloscope-mcp calls (scope_hint: run `setup` in order, then `tool` with `args`).",
        "endpoints": [
            {"method": "GET", "path": "/api", "desc": "this document"},
            {"method": "GET", "path": "/api/status", "desc": "current mode, params, description, pins, expected bytes, scope_hint, last_error, wifi, applied (generator has switched to this mode), frames_sent (frames since the mode was set; parallel: clock cycles; pwm: always 0)"},
            {"method": "PUT", "path": "/api/mode", "body": {"mode": "uart", "params": {"baud": 9600}},
             "desc": "switch mode; omitted params use defaults; returns new status or 400 {error, field, allowed}"},
            {"method": "POST", "path": "/api/stop", "desc": "same as mode idle"},
            {"method": "GET", "path": "/api/pins", "desc": "full wiring table"},
            {"method": "GET", "path": "/api/wifi", "desc": "network state"},
            {"method": "POST", "path": "/api/wifi", "body": {"ssid": "lab", "password": "secret123"},
             "desc": "save credentials and reboot into station mode (falls back to AP if join fails)"},
            {"method": "DELETE", "path": "/api/wifi", "desc": "erase credentials and reboot into AP setup mode"}
        ],
        "payload_rule": "byte modes accept `payload` (text) or `payload_hex` (\"DE AD BE EF\"), not both; one frame must fit in 1000 ms on the wire. interval_ms is the idle gap after each frame",
        "modes": {
            "idle": {"params": {}},
            "pwm": {"defaults": Pwm::default(), "ranges": {"freq_hz": "10..=1000000", "duty_pct": "0..=100"}},
            "uart": {"defaults": Uart::default(), "default_payload": "HELLO\\n",
                     "ranges": {"baud": "300..=5000000", "data_bits": "5..=8", "parity": "none|even|odd", "stop_bits": "1..=2", "payload": "1..=256 bytes", "interval_ms": "1..=10000"}},
            "i2c": {"defaults": I2c::default(), "default_payload_hex": "DE AD BE EF",
                    "ranges": {"freq_hz": "1000..=100000", "address": "0x08..=0x77 (7-bit, decimal in JSON)", "payload": "1..=32 bytes", "interval_ms": "1..=10000"}},
            "spi": {"defaults": Spi::default(), "default_payload_hex": "A5 5A 00 FF",
                    "ranges": {"freq_hz": "100000..=10000000", "mode": "0..=3", "payload": "1..=64 bytes", "interval_ms": "1..=10000"}},
            "can": {"defaults": Can::default(), "default_payload_hex": "01 02 03 04 05 06 07 08",
                    "ranges": {"bitrate": "125000|250000|500000|1000000", "id": "0..=0x7FF, or 0..=0x1FFFFFFF if extended", "payload": "1..=8 bytes", "interval_ms": "1..=10000"}},
            "lin": {"defaults": Lin::default(), "default_payload_hex": "01 02 03 04",
                    "ranges": {"baud": "2400..=20000", "id": "0..=0x3F", "checksum": "classic|enhanced", "payload": "1..=8 bytes", "interval_ms": "1..=10000"}},
            "parallel": {"defaults": Parallel::default(), "ranges": {"clock_hz": "1..=10000"}}
        },
        "pins": pins::all(),
        "note": crate::status::LA_NOTE
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_every_mode_and_defaults_are_accepted() {
        let d = describe();
        for name in MODES {
            let entry = &d["modes"][*name];
            assert!(entry.is_object(), "{name} missing");
            let params = entry.get("defaults").cloned().unwrap_or(json!({}));
            let body = json!({"mode": name, "params": params}).to_string();
            Mode::from_json(body.as_bytes()).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        }
        assert_eq!(d["pins"].as_array().unwrap().len(), 16);
    }
}
