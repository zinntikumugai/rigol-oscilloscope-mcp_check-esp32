use crate::ApiError;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Credentials {
    pub ssid: String,
    #[serde(default)]
    pub password: String,
}

impl Credentials {
    pub fn from_json(body: &[u8]) -> Result<Self, ApiError> {
        let c: Self = serde_json::from_slice(body).map_err(|e| ApiError::new(format!("invalid JSON: {e}")))?;
        if c.ssid.is_empty() || c.ssid.len() > 32 {
            return Err(ApiError::field("ssid", "ssid must be 1-32 bytes", "1-32 bytes"));
        }
        if !c.password.is_empty() && !(8..=63).contains(&c.password.len()) {
            return Err(ApiError::field("password", "WPA2 password must be 8-63 bytes", "\"\" (open) or 8-63 bytes"));
        }
        Ok(c)
    }
}

/// Network state reported in /api/status.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct WifiInfo {
    /// "ap" (setup / fallback access point) or "sta" (joined a network)
    pub mode: &'static str,
    pub ssid: String,
    pub ip: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_valid() {
        let c = Credentials::from_json(br#"{"ssid":"lab","password":"12345678"}"#).unwrap();
        assert_eq!(c.ssid, "lab");
        assert_eq!(Credentials::from_json(br#"{"ssid":"open"}"#).unwrap().password, "");
    }

    #[test]
    fn rejects_invalid() {
        assert_eq!(Credentials::from_json(br#"{"ssid":""}"#).unwrap_err().field.as_deref(), Some("ssid"));
        let long = format!(r#"{{"ssid":"{}"}}"#, "x".repeat(33));
        assert!(Credentials::from_json(long.as_bytes()).is_err());
        assert_eq!(
            Credentials::from_json(br#"{"ssid":"a","password":"short"}"#).unwrap_err().field.as_deref(),
            Some("password")
        );
        assert!(Credentials::from_json(br#"{"ssid":"a","pass":"x"}"#).is_err());
        assert!(Credentials::from_json(b"nope").is_err());
    }
}
