use std::time::Duration;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AlgorithmStats {
    pub source_blocks: u64,
    pub source_weak_checksums: u64,
    pub source_strong_hashes: u64,
    pub scan_initializations: u64,
    pub rolling_updates: u64,
    pub weak_candidate_hits: u64,
    pub target_strong_hashes: u64,
    pub strong_candidate_comparisons: u64,
    pub strong_candidate_mismatches: u64,
    pub copy_operations: u64,
    pub data_operations: u64,
    pub reused_bytes: u64,
    pub literal_bytes: u64,
}

impl AlgorithmStats {
    pub fn matching_percentage(&self, target_size: u64) -> f64 {
        percentage(self.reused_bytes, target_size)
    }

    pub fn transfer_percentage(&self, target_size: u64) -> f64 {
        percentage(self.literal_bytes, target_size)
    }
}

pub fn percentage(part: u64, total: u64) -> f64 {
    if total == 0 {
        0.0
    } else {
        part as f64 / total as f64 * 100.0
    }
}

#[derive(Debug, Clone, Default)]
pub struct PhaseTimings {
    pub signature: Duration,
    pub scan: Duration,
    pub serialization: Duration,
    pub reconstruction: Duration,
}
