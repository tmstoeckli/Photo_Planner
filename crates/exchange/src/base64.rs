//! Base64 (RFC 4648, Standardalphabet) für Bilddaten aus der Oberfläche.

/// Dekodiert Base64; `None` bei ungültigen Zeichen oder Länge. Füllzeichen `=` am Ende sind erlaubt.
pub fn decode(s: &str) -> Option<Vec<u8>> {
    let val = |c: u8| -> Option<u32> {
        Some(match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        } as u32)
    };
    let b = s.trim_end_matches('=').as_bytes();
    if b.len() % 4 == 1 {
        return None;
    }
    let mut out = Vec::with_capacity(b.len() * 3 / 4);
    for chunk in b.chunks(4) {
        let mut n = 0u32;
        for (i, &c) in chunk.iter().enumerate() {
            n |= val(c)? << (18 - 6 * i);
        }
        let bytes = n.to_be_bytes();
        out.extend_from_slice(&bytes[1..chunk.len()]);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::decode;

    #[test]
    fn round_trip_vectors() {
        assert_eq!(decode("TWFu").as_deref(), Some(&b"Man"[..]));
        assert_eq!(decode("TWE=").as_deref(), Some(&b"Ma"[..]));
        assert_eq!(decode("TQ==").as_deref(), Some(&b"M"[..]));
        assert_eq!(decode("").as_deref(), Some(&b""[..]));
        assert_eq!(
            decode("iVBORw0KGgo=").as_deref(),
            Some(&[0x89, b'P', b'N', b'G', 13, 10, 26, 10][..])
        );
        assert!(decode("T").is_none());
        assert!(decode("TW!u").is_none());
    }
}
