use rsync_delta_demo::checksum::RollingChecksum;

#[test]
fn known_calculation_and_one_step() {
    let checksum = RollingChecksum::from_window(b"ABC");
    let a = 65 + 66 + 67;
    let b = 3 * 65 + 2 * 66 + 67;
    assert_eq!(checksum.value(), (b << 16) | a);
    let mut rolling = RollingChecksum::from_window(b"ABCD");
    rolling.roll(b'A', b'E');
    assert_eq!(
        rolling.value(),
        RollingChecksum::from_window(b"BCDE").value()
    );
}

#[test]
fn rolling_matches_recalculation_at_every_offset() {
    let bytes: Vec<u8> = (0..4096).map(|i| ((i * 31 + 7) % 256) as u8).collect();
    for length in [1, 2, 3, 4, 7, 16, 31, 64, 255] {
        let mut rolling = RollingChecksum::from_window(&bytes[..length]);
        for offset in 1..=bytes.len() - length {
            rolling.roll(bytes[offset - 1], bytes[offset + length - 1]);
            assert_eq!(
                rolling.value(),
                RollingChecksum::from_window(&bytes[offset..offset + length]).value(),
                "length={length}, offset={offset}"
            );
        }
    }
}

#[test]
fn wrapping_behavior_matches_recalculation() {
    let mut bytes = vec![0xff; 2048];
    bytes.extend(vec![0; 2048]);
    let length = 1024;
    let mut rolling = RollingChecksum::from_window(&bytes[..length]);
    for offset in 1..=bytes.len() - length {
        rolling.roll(bytes[offset - 1], bytes[offset + length - 1]);
        assert_eq!(
            rolling.value(),
            RollingChecksum::from_window(&bytes[offset..offset + length]).value()
        );
    }
}
