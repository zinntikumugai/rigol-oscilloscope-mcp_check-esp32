//! Bit-banged I2C write transaction as a list of (SCL, SDA) levels, one entry per half clock period.
//! Bit-banging (instead of the I2C peripheral) keeps clocking data bytes even though no slave ACKs,
//! so every byte is visible on the analyzer. Apply each step with SCL-low-first / SCL-high-last
//! ordering (see `firmware/src/gen.rs`) so SDA only changes while SCL is low, except START/STOP.

pub type Step = (bool, bool);

pub fn i2c_write(addr7: u8, data: &[u8]) -> Vec<Step> {
    let mut s = vec![(true, true), (true, false)]; // idle, START
    let byte = |b: u8, s: &mut Vec<Step>| {
        for i in (0..8).rev() {
            let bit = (b >> i) & 1 == 1;
            s.push((false, bit));
            s.push((true, bit));
        }
        s.push((false, true)); // ACK slot: SDA released (NACK unless a slave pulls it low)
        s.push((true, true));
    };
    byte(addr7 << 1, &mut s); // R/W = 0 (write)
    for &d in data {
        byte(d, &mut s);
    }
    s.extend([(false, false), (true, false), (true, true)]); // STOP
    s
}

/// LEDC duty resolution for a PWM frequency: the most bits the 80 MHz APB clock allows, capped at 14 (ESP32-S3 max).
pub fn pwm_resolution_bits(freq_hz: u32) -> u8 {
    let mut bits = 14;
    while bits > 1 && (80_000_000u64 >> bits) < u64::from(freq_hz) {
        bits -= 1;
    }
    bits
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pwm_resolution() {
        assert_eq!(pwm_resolution_bits(10), 14);
        assert_eq!(pwm_resolution_bits(1_000), 14);
        assert_eq!(pwm_resolution_bits(1_000_000), 6); // 80M/64 = 1.25M >= 1M
        assert_eq!(pwm_resolution_bits(40_000_000), 1);
    }

    /// Minimal I2C decoder: returns (bytes incl. address, saw_start, saw_stop).
    fn decode(steps: &[Step]) -> (Vec<u8>, bool, bool) {
        let (mut start, mut stop) = (false, false);
        let mut bits = Vec::new();
        for w in steps.windows(2) {
            let ((c0, d0), (c1, d1)) = (w[0], w[1]);
            if c0 && c1 && d0 && !d1 {
                start = true;
            }
            if c0 && c1 && !d0 && d1 {
                stop = true;
            }
            if !c0 && c1 {
                bits.push(d1);
            }
        }
        let bytes = bits
            .chunks(9)
            .filter(|c| c.len() == 9)
            .map(|c| c[..8].iter().fold(0u8, |a, &b| (a << 1) | b as u8))
            .collect();
        (bytes, start, stop)
    }

    #[test]
    fn roundtrip() {
        let steps = i2c_write(0x50, &[0xDE, 0xAD, 0x00, 0xFF]);
        let (bytes, start, stop) = decode(&steps);
        assert!(start && stop);
        assert_eq!(bytes, vec![0xA0, 0xDE, 0xAD, 0x00, 0xFF]);
        // 2 (idle+start) + 5 bytes * 18 + 3 (stop)
        assert_eq!(steps.len(), 2 + 5 * 18 + 3);
    }

    #[test]
    fn sda_changes_only_while_scl_low_except_start_stop() {
        let steps = i2c_write(0x7F, &[0x55]);
        let n = steps.len();
        for (i, w) in steps.windows(2).enumerate() {
            let ((c0, d0), (c1, d1)) = (w[0], w[1]);
            if c0 && c1 && d0 != d1 {
                assert!(i == 0 || i == n - 2, "SDA moved while SCL high at step {i}");
            }
        }
    }
}
