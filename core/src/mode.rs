//! Output modes and their parameters. One mode runs at a time.
use crate::ApiError;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const MODES: &[&str] = &["idle", "pwm", "uart", "i2c", "spi", "can", "lin", "parallel"];

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "mode", content = "params", rename_all = "lowercase")]
pub enum Mode {
    Idle,
    Pwm(Pwm),
    Uart(Uart),
    I2c(I2c),
    Spi(Spi),
    Can(Can),
    Lin(Lin),
    Parallel(Parallel),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Pwm {
    pub freq_hz: u32,
    pub duty_pct: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Parity {
    None,
    Even,
    Odd,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Uart {
    pub baud: u32,
    pub data_bits: u8,
    pub parity: Parity,
    pub stop_bits: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub payload: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub payload_hex: Option<String>,
    pub interval_ms: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct I2c {
    pub freq_hz: u32,
    /// 7-bit address
    pub address: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub payload: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub payload_hex: Option<String>,
    pub interval_ms: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Spi {
    pub freq_hz: u32,
    /// SPI mode 0-3 (CPOL/CPHA)
    pub mode: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub payload: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub payload_hex: Option<String>,
    pub interval_ms: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Can {
    pub bitrate: u32,
    pub id: u32,
    pub extended: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub payload: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub payload_hex: Option<String>,
    pub interval_ms: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LinChecksum {
    /// LIN 1.x: data only
    Classic,
    /// LIN 2.x: PID + data
    Enhanced,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Lin {
    pub baud: u32,
    /// 6-bit frame id
    pub id: u8,
    pub checksum: LinChecksum,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub payload: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub payload_hex: Option<String>,
    pub interval_ms: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Parallel {
    /// Rate of the CLK line; the 8-bit counter advances once per clock.
    pub clock_hz: u32,
}

impl Default for Pwm {
    fn default() -> Self {
        Self { freq_hz: 1000, duty_pct: 50 }
    }
}
impl Default for Uart {
    fn default() -> Self {
        Self { baud: 115_200, data_bits: 8, parity: Parity::None, stop_bits: 1, payload: None, payload_hex: None, interval_ms: 100 }
    }
}
impl Default for I2c {
    fn default() -> Self {
        Self { freq_hz: 100_000, address: 0x50, payload: None, payload_hex: None, interval_ms: 100 }
    }
}
impl Default for Spi {
    fn default() -> Self {
        Self { freq_hz: 1_000_000, mode: 0, payload: None, payload_hex: None, interval_ms: 100 }
    }
}
impl Default for Can {
    fn default() -> Self {
        Self { bitrate: 500_000, id: 0x123, extended: false, payload: None, payload_hex: None, interval_ms: 100 }
    }
}
impl Default for Lin {
    fn default() -> Self {
        Self { baud: 19_200, id: 0x10, checksum: LinChecksum::Enhanced, payload: None, payload_hex: None, interval_ms: 100 }
    }
}
impl Default for Parallel {
    fn default() -> Self {
        Self { clock_hz: 1000 }
    }
}

pub const DEFAULT_UART_PAYLOAD: &[u8] = b"HELLO\n";
pub const DEFAULT_I2C_PAYLOAD: &[u8] = &[0xDE, 0xAD, 0xBE, 0xEF];
pub const DEFAULT_SPI_PAYLOAD: &[u8] = &[0xA5, 0x5A, 0x00, 0xFF];
pub const DEFAULT_CAN_PAYLOAD: &[u8] = &[0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08];
pub const DEFAULT_LIN_PAYLOAD: &[u8] = &[0x01, 0x02, 0x03, 0x04];
pub const CAN_BITRATES: &[u32] = &[125_000, 250_000, 500_000, 1_000_000];

fn range(field: &str, v: u32, lo: u32, hi: u32) -> Result<(), ApiError> {
    if (lo..=hi).contains(&v) {
        Ok(())
    } else {
        Err(ApiError::field(field, format!("{field}={v} out of range"), format!("{lo}..={hi}")))
    }
}

/// Parses "DE AD be,ef" / "0xDE 0xAD" / "deadbeef" into bytes.
pub fn parse_hex(s: &str) -> Option<Vec<u8>> {
    let clean: String = s
        .split(|c: char| c.is_whitespace() || c == ',')
        .map(|t| t.trim_start_matches("0x").trim_start_matches("0X"))
        .collect();
    if clean.len() % 2 != 0 {
        return None;
    }
    (0..clean.len()).step_by(2).map(|i| u8::from_str_radix(clean.get(i..i + 2)?, 16).ok()).collect()
}

fn payload(text: &Option<String>, hex: &Option<String>, default: &[u8], max: usize) -> Result<Vec<u8>, ApiError> {
    let allowed = format!("either `payload` (text) or `payload_hex` (e.g. \"DE AD BE EF\"), 1-{max} bytes");
    let bytes = match (text, hex) {
        (Some(_), Some(_)) => return Err(ApiError::field("payload", "give only one of payload / payload_hex", allowed)),
        (Some(t), None) => t.as_bytes().to_vec(),
        (None, Some(h)) => parse_hex(h).ok_or_else(|| ApiError::field("payload_hex", "invalid hex", allowed.clone()))?,
        (None, None) => default.to_vec(),
    };
    if bytes.is_empty() || bytes.len() > max {
        return Err(ApiError::field("payload", format!("payload is {} bytes", bytes.len()), allowed));
    }
    Ok(bytes)
}

fn parse<T: DeserializeOwned>(p: Value) -> Result<T, ApiError> {
    serde_json::from_value(p).map_err(|e| ApiError::new(format!("invalid params: {e}")))
}

impl Mode {
    /// Parses `{"mode":"uart","params":{...}}`; omitted params take defaults. Validates ranges.
    pub fn from_json(body: &[u8]) -> Result<Mode, ApiError> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Req {
            mode: String,
            #[serde(default)]
            params: Option<Value>,
        }
        let r: Req = serde_json::from_slice(body).map_err(|e| ApiError::new(format!("invalid JSON: {e}")))?;
        let p = r.params.unwrap_or_else(|| Value::Object(Default::default()));
        let m = match r.mode.as_str() {
            "idle" => Mode::Idle,
            "pwm" => Mode::Pwm(parse(p)?),
            "uart" => Mode::Uart(parse(p)?),
            "i2c" => Mode::I2c(parse(p)?),
            "spi" => Mode::Spi(parse(p)?),
            "can" => Mode::Can(parse(p)?),
            "lin" => Mode::Lin(parse(p)?),
            "parallel" => Mode::Parallel(parse(p)?),
            other => return Err(ApiError::field("mode", format!("unknown mode '{other}'"), MODES.join(", "))),
        };
        m.validate()?;
        Ok(m)
    }

    pub fn name(&self) -> &'static str {
        match self {
            Mode::Idle => "idle",
            Mode::Pwm(_) => "pwm",
            Mode::Uart(_) => "uart",
            Mode::I2c(_) => "i2c",
            Mode::Spi(_) => "spi",
            Mode::Can(_) => "can",
            Mode::Lin(_) => "lin",
            Mode::Parallel(_) => "parallel",
        }
    }

    /// Bytes put on the wire per frame (resolved payload). Empty for non-byte modes.
    pub fn payload(&self) -> Vec<u8> {
        self.try_payload().unwrap_or_default()
    }

    fn try_payload(&self) -> Result<Vec<u8>, ApiError> {
        match self {
            Mode::Uart(u) => payload(&u.payload, &u.payload_hex, DEFAULT_UART_PAYLOAD, 256),
            Mode::I2c(i) => payload(&i.payload, &i.payload_hex, DEFAULT_I2C_PAYLOAD, 32),
            Mode::Spi(s) => payload(&s.payload, &s.payload_hex, DEFAULT_SPI_PAYLOAD, 64),
            Mode::Can(c) => payload(&c.payload, &c.payload_hex, DEFAULT_CAN_PAYLOAD, 8),
            Mode::Lin(l) => payload(&l.payload, &l.payload_hex, DEFAULT_LIN_PAYLOAD, 8),
            _ => Ok(Vec::new()),
        }
    }

    /// Approximate time one frame occupies the wire. Mode switches wait for the current frame,
    /// so frames are capped at 1 s to keep switching responsive.
    pub fn frame_us(&self) -> u64 {
        let n = self.payload().len() as u64;
        let us = |bits: u64, rate: u32| bits * 1_000_000 / u64::from(rate.max(1));
        match self {
            Mode::Uart(u) => us(n * (1 + u64::from(u.data_bits) + u64::from(u.parity != Parity::None) + u64::from(u.stop_bits)), u.baud),
            Mode::Lin(l) => us(14 + (n + 3) * 10, l.baud),
            Mode::I2c(i) => us((n + 1) * 9 + 2, i.freq_hz),
            Mode::Spi(s) => us(n * 8, s.freq_hz),
            Mode::Can(c) => us((47 + n * 8) * 6 / 5, c.bitrate), // +20% for bit stuffing
            _ => 0,
        }
    }

    pub fn validate(&self) -> Result<(), ApiError> {
        self.try_payload()?;
        // Range checks first: the frame-length check below is derived from them (issue #4).
        match self {
            Mode::Idle => Ok(()),
            Mode::Pwm(p) => {
                range("freq_hz", p.freq_hz, 10, 1_000_000)?;
                range("duty_pct", p.duty_pct.into(), 0, 100)
            }
            Mode::Uart(u) => {
                range("baud", u.baud, 300, 5_000_000)?;
                range("data_bits", u.data_bits.into(), 5, 8)?;
                range("stop_bits", u.stop_bits.into(), 1, 2)?;
                range("interval_ms", u.interval_ms, 1, 10_000)
            }
            Mode::I2c(i) => {
                // bit-banged: above ~100 kHz the software delay loop is not accurate
                range("freq_hz", i.freq_hz, 1_000, 100_000)?;
                range("address", i.address.into(), 0x08, 0x77)?;
                range("interval_ms", i.interval_ms, 1, 10_000)
            }
            Mode::Spi(s) => {
                // ESP32-S3 SPI clock divider cannot go below ~78 kHz
                range("freq_hz", s.freq_hz, 100_000, 10_000_000)?;
                range("mode", s.mode.into(), 0, 3)?;
                range("interval_ms", s.interval_ms, 1, 10_000)
            }
            Mode::Can(c) => {
                if !CAN_BITRATES.contains(&c.bitrate) {
                    return Err(ApiError::field("bitrate", format!("bitrate={} not supported", c.bitrate), "125000, 250000, 500000, 1000000"));
                }
                range("id", c.id, 0, if c.extended { 0x1FFF_FFFF } else { 0x7FF })?;
                range("interval_ms", c.interval_ms, 1, 10_000)
            }
            Mode::Lin(l) => {
                // rigol-oscilloscope-mcp configure_decode accepts LIN baud >= 2400
                range("baud", l.baud, 2_400, 20_000)?;
                range("id", l.id.into(), 0, 0x3F)?;
                range("interval_ms", l.interval_ms, 1, 10_000)
            }
            Mode::Parallel(p) => range("clock_hz", p.clock_hz, 1, 10_000),
        }?;
        let us = self.frame_us();
        if us > 1_000_000 {
            return Err(ApiError::field("payload", format!("one frame would take {} ms on the wire", us / 1000),
                "frames up to 1000 ms: shorten the payload or raise the bit rate"));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(s: &str) -> Result<Mode, ApiError> {
        Mode::from_json(s.as_bytes())
    }

    #[test]
    fn defaults_when_params_omitted() {
        assert_eq!(m(r#"{"mode":"uart"}"#).unwrap(), Mode::Uart(Uart::default()));
        assert_eq!(m(r#"{"mode":"idle"}"#).unwrap(), Mode::Idle);
        let u = m(r#"{"mode":"uart","params":{"baud":9600}}"#).unwrap();
        assert_eq!(u, Mode::Uart(Uart { baud: 9600, ..Uart::default() }));
        assert_eq!(u.payload(), b"HELLO\n");
    }

    #[test]
    fn every_mode_default_is_valid() {
        for name in MODES {
            let mode = m(&format!(r#"{{"mode":"{name}"}}"#)).unwrap();
            assert_eq!(mode.name(), *name);
        }
    }

    #[test]
    fn unknown_mode_lists_allowed() {
        let e = m(r#"{"mode":"jtag"}"#).unwrap_err();
        assert_eq!(e.field.as_deref(), Some("mode"));
        assert!(e.allowed.unwrap().contains("uart"));
    }

    #[test]
    fn unknown_param_rejected() {
        let e = m(r#"{"mode":"uart","params":{"bauds":9600}}"#).unwrap_err();
        assert!(e.error.contains("bauds"), "{}", e.error);
    }

    #[test]
    fn range_errors_name_the_field() {
        let e = m(r#"{"mode":"pwm","params":{"freq_hz":5}}"#).unwrap_err();
        assert_eq!(e.field.as_deref(), Some("freq_hz"));
        assert_eq!(e.allowed.as_deref(), Some("10..=1000000"));
        assert_eq!(m(r#"{"mode":"can","params":{"bitrate":100000}}"#).unwrap_err().field.as_deref(), Some("bitrate"));
        assert!(m(r#"{"mode":"can","params":{"id":2048}}"#).is_err());
        assert!(m(r#"{"mode":"can","params":{"id":2048,"extended":true}}"#).is_ok());
        assert!(m(r#"{"mode":"lin","params":{"id":64}}"#).is_err());
        assert!(m(r#"{"mode":"spi","params":{"mode":4}}"#).is_err());
        assert!(m(r#"{"mode":"uart","params":{"parity":"mark"}}"#).is_err());
    }

    #[test]
    fn ranges_match_hardware_and_mcp_limits() {
        // ESP32-S3 SPI divider bottoms out near 78 kHz
        assert!(m(r#"{"mode":"spi","params":{"freq_hz":50000}}"#).is_err());
        assert!(m(r#"{"mode":"spi","params":{"freq_hz":100000}}"#).is_ok());
        // rigol-oscilloscope-mcp configure_decode requires LIN baud >= 2400
        assert!(m(r#"{"mode":"lin","params":{"baud":2000}}"#).is_err());
        assert!(m(r#"{"mode":"lin","params":{"baud":2400}}"#).is_ok());
    }

    #[test]
    fn out_of_range_rate_reports_the_rate_not_the_frame_length() {
        // issue #4: baud=1 must name `baud`, not the derived frame-length check on `payload`
        let e = m(r#"{"mode":"uart","params":{"baud":1}}"#).unwrap_err();
        assert_eq!(e.field.as_deref(), Some("baud"));
        assert_eq!(m(r#"{"mode":"i2c","params":{"freq_hz":1}}"#).unwrap_err().field.as_deref(), Some("freq_hz"));
        assert_eq!(m(r#"{"mode":"lin","params":{"baud":1}}"#).unwrap_err().field.as_deref(), Some("baud"));
    }

    #[test]
    fn frames_longer_than_one_second_are_rejected() {
        // 256 bytes 8N1 at 300 baud = 8.5 s: mode switches would lag that long
        let long = format!(r#"{{"mode":"uart","params":{{"baud":300,"payload":"{}"}}}}"#, "x".repeat(256));
        assert_eq!(m(&long).unwrap_err().field.as_deref(), Some("payload"));
        let ok = format!(r#"{{"mode":"uart","params":{{"baud":300,"payload":"{}"}}}}"#, "x".repeat(20));
        assert!(m(&ok).is_ok());
        let i2c = format!(r#"{{"mode":"i2c","params":{{"freq_hz":1000,"payload":"{}"}}}}"#, "x".repeat(32));
        assert!(m(&i2c).is_ok()); // 33 bytes * 9 bits / 1 kHz = 0.3 s
        assert!(Mode::Uart(Uart::default()).frame_us() > 0);
    }

    #[test]
    fn payload_text_hex_and_limits() {
        let c = m(r#"{"mode":"can","params":{"payload_hex":"0xAA, bb 0C"}}"#).unwrap();
        assert_eq!(c.payload(), vec![0xAA, 0xBB, 0x0C]);
        let i = m(r#"{"mode":"i2c","params":{"payload":"hi"}}"#).unwrap();
        assert_eq!(i.payload(), b"hi");
        assert!(m(r#"{"mode":"can","params":{"payload_hex":"00 01 02 03 04 05 06 07 08"}}"#).is_err());
        assert!(m(r#"{"mode":"uart","params":{"payload":""}}"#).is_err());
        assert!(m(r#"{"mode":"uart","params":{"payload_hex":"ABC"}}"#).is_err());
        assert!(m(r#"{"mode":"uart","params":{"payload_hex":"ZZ"}}"#).is_err());
        assert_eq!(m(r#"{"mode":"uart","params":{"payload":"a","payload_hex":"61"}}"#).unwrap_err().field.as_deref(), Some("payload"));
    }

    #[test]
    fn serializes_tagged() {
        let v = serde_json::to_value(Mode::Pwm(Pwm::default())).unwrap();
        assert_eq!(v, serde_json::json!({"mode":"pwm","params":{"freq_hz":1000,"duty_pct":50}}));
    }

    #[test]
    fn bad_json() {
        assert!(m("{").is_err());
        assert!(m(r#"{"mode":"uart","extra":1}"#).is_err());
    }
}
