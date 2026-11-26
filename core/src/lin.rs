//! LIN 2.x framing helpers. The frame on the wire is: break, 0x55 sync, PID, data, checksum.

/// Protected identifier: 6-bit id + parity bits P0 (bit6) and P1 (bit7).
pub fn pid(id: u8) -> u8 {
    let b = |n: u8| (id >> n) & 1;
    let p0 = b(0) ^ b(1) ^ b(2) ^ b(4);
    let p1 = 1 ^ (b(1) ^ b(3) ^ b(4) ^ b(5));
    (id & 0x3F) | (p0 << 6) | (p1 << 7)
}

/// Inverted 8-bit sum with carry wrap-around. `pid` is `Some` for the enhanced (LIN 2.x) checksum.
pub fn checksum(pid: Option<u8>, data: &[u8]) -> u8 {
    let mut sum: u16 = pid.map_or(0, u16::from);
    for &d in data {
        sum += u16::from(d);
        if sum > 0xFF {
            sum -= 0xFF;
        }
    }
    !(sum as u8)
}

/// Baud rate at which a single 0x00 byte (start + 8 zero bits) lasts 13 bit times of `baud`: the LIN break.
pub fn break_baud(baud: u32) -> u32 {
    baud * 9 / 13
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pid_known_values() {
        assert_eq!(pid(0x00), 0x80);
        assert_eq!(pid(0x01), 0xC1);
        assert_eq!(pid(0x10), 0x50);
        assert_eq!(pid(0x3C), 0x3C);
        assert_eq!(pid(0x3D), 0x7D);
    }

    #[test]
    fn checksums() {
        let d = [0x01, 0x02, 0x03, 0x04];
        assert_eq!(checksum(None, &d), 0xF5);
        assert_eq!(checksum(Some(0x50), &d), 0xA5);
        // carry wraps: 0xFF + 0x02 = 0x101 -> 0x02 -> !0x02
        assert_eq!(checksum(None, &[0xFF, 0x02]), 0xFD);
    }

    #[test]
    fn break_is_13_bits() {
        // 9 bit-times at break_baud == 13 bit-times at baud
        let b = break_baud(19200);
        let t = 9.0 / b as f64;
        assert!((t - 13.0 / 19200.0).abs() < 1e-6);
    }
}
