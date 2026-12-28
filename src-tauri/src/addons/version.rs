//! Versiones de addons, ordenadas como lo hace Kodi (las reglas de Debian):
//! `1.0~beta1` < `1.0` < `1.0+matrix.1` < `1.0.1`.

use std::cmp::Ordering;

pub fn compare(a: &str, b: &str) -> Ordering {
    let ((epoch_a, main_a, revision_a), (epoch_b, main_b, revision_b)) = (split(a), split(b));
    epoch_a
        .cmp(&epoch_b)
        .then_with(|| component(main_a.as_bytes(), main_b.as_bytes()))
        .then_with(|| component(revision_a.as_bytes(), revision_b.as_bytes()))
}

pub fn is_newer(candidate: &str, than: &str) -> bool {
    compare(candidate, than) == Ordering::Greater
}

/// `época:versión-revisión`.
fn split(version: &str) -> (u32, &str, &str) {
    let version = version.trim();
    let (epoch, rest) = version
        .split_once(':')
        .map_or((0, version), |(epoch, rest)| {
            (epoch.parse().unwrap_or(0), rest)
        });
    let (main, revision) = rest.split_once('-').unwrap_or((rest, ""));
    (epoch, main, revision)
}

/// Fuera de los números, `~` va antes que nada, incluso que el final, y las
/// letras antes que los demás signos.
fn weight(byte: Option<&u8>) -> i32 {
    match byte {
        None => 0,
        Some(b'~') => -1,
        Some(byte) if byte.is_ascii_digit() => 0,
        Some(byte) if byte.is_ascii_alphabetic() => i32::from(*byte),
        Some(byte) => i32::from(*byte) + 256,
    }
}

/// Separa los dígitos del principio, sin ceros a la izquierda.
fn number(bytes: &[u8]) -> (&[u8], &[u8]) {
    let end = bytes
        .iter()
        .position(|byte| !byte.is_ascii_digit())
        .unwrap_or(bytes.len());
    let (digits, rest) = bytes.split_at(end);
    let zeros = digits.iter().take_while(|byte| **byte == b'0').count();
    (&digits[zeros..], rest)
}

fn component(mut a: &[u8], mut b: &[u8]) -> Ordering {
    let is_text = |bytes: &[u8]| bytes.first().is_some_and(|byte| !byte.is_ascii_digit());
    while !a.is_empty() || !b.is_empty() {
        while is_text(a) || is_text(b) {
            let order = weight(a.first()).cmp(&weight(b.first()));
            if order != Ordering::Equal {
                return order;
            }
            // Pesan igual y uno es texto: son el mismo carácter.
            (a, b) = (&a[1..], &b[1..]);
        }
        let ((digits_a, rest_a), (digits_b, rest_b)) = (number(a), number(b));
        let order = digits_a
            .len()
            .cmp(&digits_b.len())
            .then_with(|| digits_a.cmp(digits_b));
        if order != Ordering::Equal {
            return order;
        }
        (a, b) = (rest_a, rest_b);
    }
    Ordering::Equal
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orders_like_kodi() {
        let ascending = [
            "0.9",
            "1.0~beta1",
            "1.0~beta2",
            "1.0",
            "1.0+matrix.1",
            "1.0+matrix.2",
            "1.0.1",
            "1.0.1.fix2",
            "1.0.1.fix19",
            "1.0.2",
            "1.2",
            "1.10",
            "2024.10.17+matrix.1",
            "2026.4.9",
            "1:0.1",
        ];
        for pair in ascending.windows(2) {
            assert!(is_newer(pair[1], pair[0]), "{} < {}", pair[0], pair[1]);
            assert!(!is_newer(pair[0], pair[1]), "{} < {}", pair[0], pair[1]);
        }
    }

    #[test]
    fn equal_versions_are_not_newer() {
        for (a, b) in [
            ("1.0", "1.0"),
            ("1.01", "1.1"),
            ("1.0-2", "1.0-2"),
            ("", ""),
        ] {
            assert_eq!(compare(a, b), Ordering::Equal, "{a} = {b}");
        }
        assert!(is_newer("1.0-3", "1.0-2"));
    }
}
