use std::collections::HashMap;

use sha2::{Digest, Sha256};

use crate::{AlgorithmStats, BlockSignature, DeltaError, SignatureKey};

#[derive(Debug, Clone)]
pub struct SignatureTable {
    pub block_size: usize,
    pub source_size: usize,
    pub blocks: Vec<BlockSignature>,
    lookup: HashMap<SignatureKey, Vec<BlockSignature>>,
}

impl SignatureTable {
    pub fn candidates(&self, length: usize, weak: u32) -> &[BlockSignature] {
        let Ok(length) = u32::try_from(length) else {
            return &[];
        };
        self.lookup
            .get(&SignatureKey { length, weak })
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    pub fn final_partial_length(&self) -> Option<usize> {
        let remainder = self.source_size % self.block_size;
        (remainder != 0).then_some(remainder)
    }

    pub fn from_blocks(
        block_size: usize,
        source_size: usize,
        mut blocks: Vec<BlockSignature>,
    ) -> Result<Self, DeltaError> {
        if block_size == 0 {
            return Err(DeltaError::InvalidBlockSize);
        }
        blocks.sort_by_key(|block| block.index);
        let mut lookup: HashMap<SignatureKey, Vec<BlockSignature>> = HashMap::new();
        for block in &blocks {
            lookup
                .entry(SignatureKey {
                    length: block.length,
                    weak: block.weak,
                })
                .or_default()
                .push(block.clone());
        }
        Ok(Self {
            block_size,
            source_size,
            blocks,
            lookup,
        })
    }
}

pub fn sha256(bytes: &[u8]) -> [u8; 32] {
    Sha256::digest(bytes).into()
}

pub fn build_signatures(
    source: &[u8],
    block_size: usize,
    stats: &mut AlgorithmStats,
) -> Result<SignatureTable, DeltaError> {
    if block_size == 0 {
        return Err(DeltaError::InvalidBlockSize);
    }
    u32::try_from(block_size).map_err(|_| DeltaError::InvalidBlockSize)?;
    let count = source
        .len()
        .checked_add(block_size - 1)
        .ok_or(DeltaError::SourceTooLarge)?
        / block_size;
    u32::try_from(count).map_err(|_| DeltaError::SourceTooLarge)?;
    let mut blocks = Vec::with_capacity(count);
    for (index, block) in source.chunks(block_size).enumerate() {
        let signature = BlockSignature {
            index: u32::try_from(index).map_err(|_| DeltaError::SourceTooLarge)?,
            offset: u64::try_from(
                index
                    .checked_mul(block_size)
                    .ok_or(DeltaError::SourceTooLarge)?,
            )
            .map_err(|_| DeltaError::SourceTooLarge)?,
            length: u32::try_from(block.len()).map_err(|_| DeltaError::SourceTooLarge)?,
            weak: crate::checksum::RollingChecksum::from_window(block).value(),
            strong: sha256(block),
        };
        stats.source_blocks += 1;
        stats.source_weak_checksums += 1;
        stats.source_strong_hashes += 1;
        blocks.push(signature);
    }
    SignatureTable::from_blocks(block_size, source.len(), blocks)
}
