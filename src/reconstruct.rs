use crate::{Delta, DeltaError, DeltaOp};

pub fn apply_delta(source: &[u8], delta: &Delta) -> Result<Vec<u8>, DeltaError> {
    if delta.block_size == 0 {
        return Err(DeltaError::InvalidBlockSize);
    }
    if u64::try_from(source.len()).map_err(|_| DeltaError::SourceTooLarge)? != delta.source_size {
        return Err(DeltaError::SourceSizeMismatch);
    }
    let capacity = usize::try_from(delta.target_size).map_err(|_| DeltaError::TargetTooLarge)?;
    let mut output = Vec::with_capacity(capacity);
    for operation in &delta.operations {
        match operation {
            DeltaOp::Copy {
                block_index,
                length,
            } => {
                validate_copy(delta, *block_index, *length)?;
                let offset = u64::from(*block_index)
                    .checked_mul(u64::from(delta.block_size))
                    .ok_or(DeltaError::CopyOutOfBounds)?;
                let end = offset
                    .checked_add(u64::from(*length))
                    .ok_or(DeltaError::CopyOutOfBounds)?;
                let start = usize::try_from(offset).map_err(|_| DeltaError::CopyOutOfBounds)?;
                let end = usize::try_from(end).map_err(|_| DeltaError::CopyOutOfBounds)?;
                let bytes = source.get(start..end).ok_or(DeltaError::CopyOutOfBounds)?;
                output.extend_from_slice(bytes);
            }
            DeltaOp::Data(bytes) => {
                if bytes.is_empty() {
                    return Err(DeltaError::InvalidOperation("DATA length is zero"));
                }
                output.extend_from_slice(bytes);
            }
        }
        if output.len() > capacity {
            return Err(DeltaError::TargetLengthMismatch);
        }
    }
    if output.len() != capacity {
        return Err(DeltaError::TargetLengthMismatch);
    }
    Ok(output)
}

pub(crate) fn validate_copy(
    delta: &Delta,
    block_index: u32,
    length: u32,
) -> Result<(), DeltaError> {
    if length == 0 || length > delta.block_size {
        return Err(DeltaError::InvalidOperation("invalid COPY length"));
    }
    let offset = u64::from(block_index)
        .checked_mul(u64::from(delta.block_size))
        .ok_or(DeltaError::CopyOutOfBounds)?;
    if offset >= delta.source_size {
        return Err(DeltaError::CopyOutOfBounds);
    }
    let remaining = delta.source_size - offset;
    let expected = remaining.min(u64::from(delta.block_size));
    if u64::from(length) != expected {
        return Err(DeltaError::InvalidOperation(
            "COPY length does not match source block",
        ));
    }
    offset
        .checked_add(u64::from(length))
        .filter(|end| *end <= delta.source_size)
        .ok_or(DeltaError::CopyOutOfBounds)?;
    Ok(())
}
