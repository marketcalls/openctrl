//! Sound as plain bytes. That is how the encoder of Windows takes it, and how its decoders give it.

/// Two bytes for each number, which is as fine as a person can hear.
pub(super) fn to_bytes(samples: &[f32]) -> Vec<u8> {
    let most = f32::from(i16::MAX);
    let bytes = |it: &f32| ((it.clamp(-1.0, 1.0) * most).round() as i16).to_le_bytes();
    samples.iter().flat_map(bytes).collect()
}

/// From four bytes for each number if they have a point, or from two. What is left over at the end is no number.
pub(super) fn from_bytes(bytes: &[u8], has_point: bool) -> Vec<f32> {
    match has_point {
        true => {
            let numbers = bytes.as_chunks().0.iter();
            numbers.map(|it| f32::from_le_bytes(*it)).collect()
        }
        false => {
            let numbers = bytes.as_chunks().0.iter();
            numbers
                .map(|it| f32::from(i16::from_le_bytes(*it)) / 32_768.0)
                .collect()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sound_comes_back_as_it_was() {
        let samples = [0.0, 0.5, -0.5, 1.0, -1.0, 0.001];
        let back = from_bytes(&to_bytes(&samples), false);
        assert_eq!(back.len(), samples.len());
        for (one, other) in samples.iter().zip(back) {
            assert!((one - other).abs() < 0.000_1, "{one} became {other}");
        }
        let bytes: Vec<u8> = samples.iter().flat_map(|it| it.to_le_bytes()).collect();
        assert_eq!(from_bytes(&bytes, true), samples);
    }

    #[test]
    fn what_is_too_loud_or_no_number_breaks_nothing() {
        let loud = from_bytes(
            &to_bytes(&[9.0, f32::NEG_INFINITY, f32::INFINITY, f32::NAN]),
            false,
        );
        assert!(loud.iter().all(|it| it.abs() <= 1.0), "{loud:?}");
        assert_eq!(loud[3], 0.0);
        assert!(from_bytes(&[], true).is_empty());
        assert_eq!(from_bytes(&[0, 0, 7], false), [0.0]);
    }
}
