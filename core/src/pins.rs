//! Fixed wiring: ESP32-S3 GPIO -> MHO98 logic probe channel. Must match firmware/src/gen.rs.
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Pin {
    /// Logic analyzer channel to clip on.
    pub la: &'static str,
    pub gpio: u8,
    pub signal: &'static str,
}

pub const PWM_CLK: Pin = Pin { la: "D0", gpio: 1, signal: "PWM out / parallel CLK" };
pub const UART_TX: Pin = Pin { la: "D1", gpio: 2, signal: "UART TX / LIN" };
pub const I2C_SCL: Pin = Pin { la: "D2", gpio: 4, signal: "I2C SCL" };
pub const I2C_SDA: Pin = Pin { la: "D3", gpio: 5, signal: "I2C SDA" };
pub const SPI_SCLK: Pin = Pin { la: "D4", gpio: 6, signal: "SPI SCLK" };
pub const SPI_MOSI: Pin = Pin { la: "D5", gpio: 7, signal: "SPI MOSI" };
pub const SPI_CS: Pin = Pin { la: "D6", gpio: 15, signal: "SPI CS (active low)" };
pub const CAN_TX: Pin = Pin { la: "D7", gpio: 16, signal: "CAN TX (logic level)" };
pub const PAR_DATA: [Pin; 8] = [
    Pin { la: "D8", gpio: 8, signal: "parallel bit0" },
    Pin { la: "D9", gpio: 9, signal: "parallel bit1" },
    Pin { la: "D10", gpio: 10, signal: "parallel bit2" },
    Pin { la: "D11", gpio: 11, signal: "parallel bit3" },
    Pin { la: "D12", gpio: 12, signal: "parallel bit4" },
    Pin { la: "D13", gpio: 13, signal: "parallel bit5" },
    Pin { la: "D14", gpio: 14, signal: "parallel bit6" },
    Pin { la: "D15", gpio: 17, signal: "parallel bit7" },
];
/// Unconnected dummy RX for the UART driver: esp-idf-hal's TX-only driver installs with a 0-byte
/// RX buffer, which ESP-IDF rejects with ESP_FAIL (issue #1). Leave this pin unconnected.
pub const UART_RX_DUMMY_GPIO: u8 = 18;
/// Hold for 3 s while running to erase WiFi credentials (held at power-on it enters ROM download mode).
pub const BOOT_BUTTON_GPIO: u8 = 0;

pub fn all() -> Vec<Pin> {
    let mut v = vec![PWM_CLK, UART_TX, I2C_SCL, I2C_SDA, SPI_SCLK, SPI_MOSI, SPI_CS, CAN_TX];
    v.extend(PAR_DATA);
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_channels_and_gpios_are_unique_and_safe() {
        let pins = all();
        let mut gpios: Vec<u8> = pins.iter().map(|p| p.gpio).collect();
        gpios.push(UART_RX_DUMMY_GPIO);
        gpios.push(BOOT_BUTTON_GPIO);
        gpios.sort();
        gpios.dedup();
        assert_eq!(gpios.len(), pins.len() + 2, "duplicate GPIO");
        gpios.retain(|&g| g != BOOT_BUTTON_GPIO); // GPIO0 is the BOOT button by design
        // strapping, USB, UART0 console, octal flash/PSRAM pins must not be used
        for bad in [0, 3, 19, 20, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 43, 44, 45, 46] {
            assert!(!gpios.contains(&bad), "GPIO{bad} is reserved");
        }
        let las: Vec<&str> = pins.iter().map(|p| p.la).collect();
        assert_eq!(las.len(), 16);
        for i in 0..16 {
            assert!(las.contains(&format!("D{i}").as_str()));
        }
    }
}
