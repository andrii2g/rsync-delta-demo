use crate::reconstruct::validate_copy;
use crate::{Delta, DeltaError, DeltaOp};

const MAGIC: &[u8; 4] = b"RSDD";
const VERSION: u8 = 1;
const HEADER_SIZE: usize = 29;

pub fn encode_delta(delta: &Delta) -> Result<Vec<u8>, DeltaError> {
    validate_delta(delta)?;
    let count = u32::try_from(delta.operations.len()).map_err(|_| DeltaError::TooManyOperations)?;
    let mut output = Vec::new();
    output.extend_from_slice(MAGIC);
    output.push(VERSION);
    output.extend_from_slice(&delta.block_size.to_le_bytes());
    output.extend_from_slice(&delta.source_size.to_le_bytes());
    output.extend_from_slice(&delta.target_size.to_le_bytes());
    output.extend_from_slice(&count.to_le_bytes());
    for operation in &delta.operations {
        match operation {
            DeltaOp::Copy {
                block_index,
                length,
            } => {
                output.push(1);
                output.extend_from_slice(&block_index.to_le_bytes());
                output.extend_from_slice(&length.to_le_bytes());
            }
            DeltaOp::Data(bytes) => {
                output.push(2);
                let length = u32::try_from(bytes.len()).map_err(|_| DeltaError::TargetTooLarge)?;
                output.extend_from_slice(&length.to_le_bytes());
                output.extend_from_slice(bytes);
            }
        }
    }
    Ok(output)
}

pub fn decode_delta(bytes: &[u8]) -> Result<Delta, DeltaError> {
    if bytes.len() < HEADER_SIZE {
        return Err(DeltaError::TruncatedDelta);
    }
    if &bytes[..4] != MAGIC {
        return Err(DeltaError::InvalidMagic);
    }
    if bytes[4] != VERSION {
        return Err(DeltaError::UnsupportedVersion(bytes[4]));
    }
    let block_size = u32::from_le_bytes(
        bytes[5..9]
            .try_into()
            .map_err(|_| DeltaError::TruncatedDelta)?,
    );
    if block_size == 0 {
        return Err(DeltaError::InvalidBlockSize);
    }
    let source_size = u64::from_le_bytes(
        bytes[9..17]
            .try_into()
            .map_err(|_| DeltaError::TruncatedDelta)?,
    );
    let target_size = u64::from_le_bytes(
        bytes[17..25]
            .try_into()
            .map_err(|_| DeltaError::TruncatedDelta)?,
    );
    let count = u32::from_le_bytes(
        bytes[25..29]
            .try_into()
            .map_err(|_| DeltaError::TruncatedDelta)?,
    );
    let mut cursor = HEADER_SIZE;
    let mut operations =
        Vec::with_capacity(usize::try_from(count).map_err(|_| DeltaError::TooManyOperations)?);
    for _ in 0..count {
        let tag = *bytes.get(cursor).ok_or(DeltaError::TruncatedDelta)?;
        cursor += 1;
        match tag {
            1 => {
                let block_index = read_u32(bytes, &mut cursor)?;
                let length = read_u32(bytes, &mut cursor)?;
                operations.push(DeltaOp::Copy {
                    block_index,
                    length,
                });
            }
            2 => {
                let length = usize::try_from(read_u32(bytes, &mut cursor)?)
                    .map_err(|_| DeltaError::TargetTooLarge)?;
                if length == 0 {
                    return Err(DeltaError::InvalidOperation("DATA length is zero"));
                }
                let end = cursor
                    .checked_add(length)
                    .ok_or(DeltaError::TruncatedDelta)?;
                let data = bytes
                    .get(cursor..end)
                    .ok_or(DeltaError::TruncatedDelta)?
                    .to_vec();
                cursor = end;
                operations.push(DeltaOp::Data(data));
            }
            other => return Err(DeltaError::UnknownOperation(other)),
        }
    }
    if cursor != bytes.len() {
        return Err(DeltaError::TrailingDeltaData);
    }
    let delta = Delta {
        block_size,
        source_size,
        target_size,
        operations,
    };
    validate_delta(&delta)?;
    Ok(delta)
}

fn read_u32(bytes: &[u8], cursor: &mut usize) -> Result<u32, DeltaError> {
    let end = cursor.checked_add(4).ok_or(DeltaError::TruncatedDelta)?;
    let value = u32::from_le_bytes(
        bytes
            .get(*cursor..end)
            .ok_or(DeltaError::TruncatedDelta)?
            .try_into()
            .map_err(|_| DeltaError::TruncatedDelta)?,
    );
    *cursor = end;
    Ok(value)
}

fn validate_delta(delta: &Delta) -> Result<(), DeltaError> {
    if delta.block_size == 0 {
        return Err(DeltaError::InvalidBlockSize);
    }
    u32::try_from(delta.operations.len()).map_err(|_| DeltaError::TooManyOperations)?;
    let mut target_length = 0_u64;
    for operation in &delta.operations {
        match operation {
            DeltaOp::Copy {
                block_index,
                length,
            } => validate_copy(delta, *block_index, *length)?,
            DeltaOp::Data(bytes) if bytes.is_empty() => {
                return Err(DeltaError::InvalidOperation("DATA length is zero"));
            }
            DeltaOp::Data(bytes) => {
                u32::try_from(bytes.len()).map_err(|_| DeltaError::TargetTooLarge)?;
            }
        }
        target_length = target_length
            .checked_add(operation.len())
            .ok_or(DeltaError::TargetTooLarge)?;
    }
    if target_length != delta.target_size {
        return Err(DeltaError::TargetLengthMismatch);
    }
    Ok(())
}
