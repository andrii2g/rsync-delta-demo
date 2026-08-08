use std::time::{Duration, Instant};

use crate::{
    AlgorithmStats, DeltaError, apply_delta, build_signatures, create_delta, encode_delta,
};

pub const DEFAULT_BLOCKS: &str = "64,128,256,512,1024,2048,4096,8192";

#[derive(Debug, Clone)]
pub struct BenchmarkResult {
    pub block_size: usize,
    pub source_blocks: u64,
    pub copy_operations: u64,
    pub data_operations: u64,
    pub reused_bytes: u64,
    pub literal_bytes: u64,
    pub matching_percentage: f64,
    pub serialized_delta_size: usize,
    pub source_strong_hashes: u64,
    pub target_strong_hashes: u64,
    pub rolling_updates: u64,
    pub signature_time: Duration,
    pub scan_time: Duration,
    pub total_time: Duration,
}

pub fn parse_block_sizes(value: &str) -> Result<Vec<usize>, DeltaError> {
    let mut sizes = value
        .split(',')
        .map(|item| {
            let trimmed = item.trim();
            let size = trimmed
                .parse::<usize>()
                .map_err(|_| DeltaError::InvalidBlockList(value.to_owned()))?;
            if size == 0 || u32::try_from(size).is_err() {
                return Err(DeltaError::InvalidBlockList(value.to_owned()));
            }
            Ok(size)
        })
        .collect::<Result<Vec<_>, _>>()?;
    if sizes.is_empty() {
        return Err(DeltaError::InvalidBlockList(value.to_owned()));
    }
    sizes.sort_unstable();
    sizes.dedup();
    Ok(sizes)
}

pub fn benchmark_block_sizes(
    source: &[u8],
    target: &[u8],
    block_sizes: &[usize],
) -> Result<Vec<BenchmarkResult>, DeltaError> {
    if block_sizes.is_empty() {
        return Err(DeltaError::InvalidBlockList(String::new()));
    }
    let mut rows = Vec::with_capacity(block_sizes.len());
    for &block_size in block_sizes {
        let total_start = Instant::now();
        let mut stats = AlgorithmStats::default();
        let start = Instant::now();
        let signatures = build_signatures(source, block_size, &mut stats)?;
        let signature_time = start.elapsed();
        let start = Instant::now();
        let delta = create_delta(&signatures, target, &mut stats)?;
        let scan_time = start.elapsed();
        let encoded = encode_delta(&delta)?;
        if apply_delta(source, &delta)? != target {
            return Err(DeltaError::VerificationFailed);
        }
        rows.push(BenchmarkResult {
            block_size,
            source_blocks: stats.source_blocks,
            copy_operations: stats.copy_operations,
            data_operations: stats.data_operations,
            reused_bytes: stats.reused_bytes,
            literal_bytes: stats.literal_bytes,
            matching_percentage: stats.matching_percentage(delta.target_size),
            serialized_delta_size: encoded.len(),
            source_strong_hashes: stats.source_strong_hashes,
            target_strong_hashes: stats.target_strong_hashes,
            rolling_updates: stats.rolling_updates,
            signature_time,
            scan_time,
            total_time: total_start.elapsed(),
        });
    }
    Ok(rows)
}
