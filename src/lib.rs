#![forbid(unsafe_code)]

pub mod benchmark;
pub mod checksum;
pub mod codec;
pub mod delta;
pub mod error;
pub mod html;
pub mod reconstruct;
pub mod scanner;
pub mod signature;
pub mod stats;

pub use benchmark::{BenchmarkResult, benchmark_block_sizes, parse_block_sizes};
pub use codec::{decode_delta, encode_delta};
pub use delta::{BlockSignature, Delta, DeltaOp, SignatureKey};
pub use error::DeltaError;
pub use reconstruct::apply_delta;
pub use scanner::create_delta;
pub use signature::{SignatureTable, build_signatures, sha256};
pub use stats::{AlgorithmStats, PhaseTimings};
