use rsync_delta_demo::{Delta, DeltaOp, decode_delta, encode_delta};

fn empty_delta() -> Delta {
    Delta {
        block_size: 4,
        source_size: 0,
        target_size: 0,
        operations: vec![],
    }
}

#[test]
fn empty_delta_has_exact_header() {
    let mut expected = b"RSDD".to_vec();
    expected.push(1);
    expected.extend_from_slice(&4_u32.to_le_bytes());
    expected.extend_from_slice(&0_u64.to_le_bytes());
    expected.extend_from_slice(&0_u64.to_le_bytes());
    expected.extend_from_slice(&0_u32.to_le_bytes());
    assert_eq!(encode_delta(&empty_delta()).unwrap(), expected);
}

#[test]
fn copy_and_data_have_exact_little_endian_bytes_and_round_trip() {
    let delta = Delta {
        block_size: 4,
        source_size: 4,
        target_size: 6,
        operations: vec![
            DeltaOp::Copy {
                block_index: 0,
                length: 4,
            },
            DeltaOp::Data(vec![0xaa, 0xbb]),
        ],
    };
    let bytes = encode_delta(&delta).unwrap();
    assert_eq!(&bytes[29..38], &[1, 0, 0, 0, 0, 4, 0, 0, 0]);
    assert_eq!(&bytes[38..], &[2, 2, 0, 0, 0, 0xaa, 0xbb]);
    assert_eq!(decode_delta(&bytes).unwrap(), delta);
}

#[test]
fn malformed_inputs_are_rejected_without_panics() {
    let valid = encode_delta(&empty_delta()).unwrap();
    for length in 0..29 {
        assert!(decode_delta(&valid[..length]).is_err());
    }
    let mut wrong_magic = valid.clone();
    wrong_magic[0] = b'X';
    assert!(decode_delta(&wrong_magic).is_err());
    let mut version = valid.clone();
    version[4] = 2;
    assert!(decode_delta(&version).is_err());
    let mut zero_block = valid.clone();
    zero_block[5..9].copy_from_slice(&0_u32.to_le_bytes());
    assert!(decode_delta(&zero_block).is_err());
    let mut unknown = valid.clone();
    unknown[25..29].copy_from_slice(&1_u32.to_le_bytes());
    unknown.push(0xff);
    assert!(decode_delta(&unknown).is_err());
    let mut short_copy = valid.clone();
    short_copy[25..29].copy_from_slice(&1_u32.to_le_bytes());
    short_copy.extend_from_slice(&[1, 0]);
    assert!(decode_delta(&short_copy).is_err());
    let mut short_data_length = valid.clone();
    short_data_length[25..29].copy_from_slice(&1_u32.to_le_bytes());
    short_data_length.extend_from_slice(&[2, 1]);
    assert!(decode_delta(&short_data_length).is_err());
    let mut short_data = valid.clone();
    short_data[17..25].copy_from_slice(&2_u64.to_le_bytes());
    short_data[25..29].copy_from_slice(&1_u32.to_le_bytes());
    short_data.extend_from_slice(&[2, 2, 0, 0, 0, 7]);
    assert!(decode_delta(&short_data).is_err());
    let mut too_many = valid.clone();
    too_many[25..29].copy_from_slice(&1_u32.to_le_bytes());
    assert!(decode_delta(&too_many).is_err());
    let mut trailing = valid;
    trailing.push(0);
    assert!(decode_delta(&trailing).is_err());
}
