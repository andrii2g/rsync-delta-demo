use crate::checksum::RollingChecksum;
use crate::{AlgorithmStats, BlockSignature, Delta, DeltaError, DeltaOp, SignatureTable, sha256};

#[derive(Debug)]
struct WindowState {
    length: usize,
    position: Option<usize>,
    checksum: Option<RollingChecksum>,
}

impl WindowState {
    fn new(length: usize) -> Self {
        Self {
            length,
            position: None,
            checksum: None,
        }
    }

    fn value(&mut self, target: &[u8], cursor: usize, stats: &mut AlgorithmStats) -> Option<u32> {
        if cursor.checked_add(self.length)? > target.len() {
            self.position = None;
            self.checksum = None;
            return None;
        }
        if self.position == Some(cursor) {
            return self.checksum.map(|sum| sum.value());
        }
        if self.position.and_then(|position| position.checked_add(1)) == Some(cursor)
            && let Some(checksum) = &mut self.checksum
        {
            checksum.roll(target[cursor - 1], target[cursor + self.length - 1]);
            self.position = Some(cursor);
            stats.rolling_updates += 1;
            return Some(checksum.value());
        }
        let checksum = RollingChecksum::from_window(&target[cursor..cursor + self.length]);
        let value = checksum.value();
        self.position = Some(cursor);
        self.checksum = Some(checksum);
        stats.scan_initializations += 1;
        Some(value)
    }
}

fn find_match<'a>(
    signatures: &'a SignatureTable,
    target: &[u8],
    cursor: usize,
    state: &mut WindowState,
    stats: &mut AlgorithmStats,
) -> Option<&'a BlockSignature> {
    let weak = state.value(target, cursor, stats)?;
    let candidates = signatures.candidates(state.length, weak);
    if candidates.is_empty() {
        return None;
    }
    stats.weak_candidate_hits += 1;
    stats.target_strong_hashes += 1;
    let digest = sha256(&target[cursor..cursor + state.length]);
    for candidate in candidates {
        stats.strong_candidate_comparisons += 1;
        if digest == candidate.strong {
            return Some(candidate);
        }
        stats.strong_candidate_mismatches += 1;
    }
    None
}

fn flush_data(pending: &mut Vec<u8>, operations: &mut Vec<DeltaOp>, stats: &mut AlgorithmStats) {
    if !pending.is_empty() {
        stats.data_operations += 1;
        stats.literal_bytes += pending.len() as u64;
        operations.push(DeltaOp::Data(std::mem::take(pending)));
    }
}

pub fn create_delta(
    signatures: &SignatureTable,
    target: &[u8],
    stats: &mut AlgorithmStats,
) -> Result<Delta, DeltaError> {
    let block_size =
        u32::try_from(signatures.block_size).map_err(|_| DeltaError::InvalidBlockSize)?;
    let source_size =
        u64::try_from(signatures.source_size).map_err(|_| DeltaError::SourceTooLarge)?;
    let target_size = u64::try_from(target.len()).map_err(|_| DeltaError::TargetTooLarge)?;
    let mut states = vec![WindowState::new(signatures.block_size)];
    if let Some(partial) = signatures.final_partial_length() {
        states.push(WindowState::new(partial));
    }
    let mut operations = Vec::new();
    let mut pending = Vec::new();
    let mut cursor = 0;
    while cursor < target.len() {
        let mut matched = None;
        for state in &mut states {
            if let Some(candidate) = find_match(signatures, target, cursor, state, stats) {
                matched = Some((candidate.index, candidate.length));
                break;
            }
        }
        if let Some((block_index, length)) = matched {
            flush_data(&mut pending, &mut operations, stats);
            operations.push(DeltaOp::Copy {
                block_index,
                length,
            });
            stats.copy_operations += 1;
            stats.reused_bytes += u64::from(length);
            cursor = cursor
                .checked_add(length as usize)
                .ok_or(DeltaError::TargetTooLarge)?;
        } else {
            pending.push(target[cursor]);
            cursor += 1;
        }
    }
    flush_data(&mut pending, &mut operations, stats);
    if stats.reused_bytes.checked_add(stats.literal_bytes) != Some(target_size) {
        return Err(DeltaError::TargetLengthMismatch);
    }
    Ok(Delta {
        block_size,
        source_size,
        target_size,
        operations,
    })
}
