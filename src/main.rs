use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use clap::{Parser, Subcommand};
use rsync_delta_demo::benchmark::DEFAULT_BLOCKS;
use rsync_delta_demo::html::{HtmlReport, generate_html};
use rsync_delta_demo::{
    AlgorithmStats, Delta, DeltaError, DeltaOp, PhaseTimings, apply_delta, benchmark_block_sizes,
    build_signatures, create_delta, decode_delta, encode_delta, parse_block_sizes,
};

#[derive(Debug, Parser)]
#[command(
    name = "rsync-delta-demo",
    version,
    about = "Educational rolling-checksum delta-transfer demo"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    Diff {
        source: PathBuf,
        target: PathBuf,
        #[arg(short = 'b', long, default_value_t = 1024, value_parser = clap::value_parser!(u32).range(1..))]
        block_size: u32,
        #[arg(short = 'd', long)]
        delta: Option<PathBuf>,
        #[arg(long)]
        html: Option<PathBuf>,
        #[arg(short, long)]
        verbose: bool,
    },
    Apply {
        source: PathBuf,
        delta: PathBuf,
        output: PathBuf,
    },
    Inspect {
        delta: PathBuf,
    },
    Benchmark {
        source: PathBuf,
        target: PathBuf,
        #[arg(long, default_value = DEFAULT_BLOCKS)]
        blocks: String,
        #[arg(long)]
        html: Option<PathBuf>,
    },
}

struct RoundTrip {
    delta: Delta,
    encoded: Vec<u8>,
    stats: AlgorithmStats,
    timings: PhaseTimings,
}

fn round_trip(source: &[u8], target: &[u8], block_size: usize) -> Result<RoundTrip, DeltaError> {
    let mut stats = AlgorithmStats::default();
    let mut timings = PhaseTimings::default();
    let start = Instant::now();
    let signatures = build_signatures(source, block_size, &mut stats)?;
    timings.signature = start.elapsed();
    let start = Instant::now();
    let delta = create_delta(&signatures, target, &mut stats)?;
    timings.scan = start.elapsed();
    let start = Instant::now();
    let encoded = encode_delta(&delta)?;
    timings.serialization = start.elapsed();
    let start = Instant::now();
    let reconstructed = apply_delta(source, &delta)?;
    timings.reconstruction = start.elapsed();
    if reconstructed != target {
        return Err(DeltaError::VerificationFailed);
    }
    Ok(RoundTrip {
        delta,
        encoded,
        stats,
        timings,
    })
}

fn main() {
    if let Err(error) = run(Cli::parse()) {
        eprintln!("error: {error}");
        std::process::exit(1);
    }
}

fn run(cli: Cli) -> Result<(), DeltaError> {
    match cli.command {
        Command::Diff {
            source,
            target,
            block_size,
            delta,
            html,
            verbose,
        } => {
            let source_bytes = fs::read(&source)?;
            let target_bytes = fs::read(&target)?;
            let result = round_trip(&source_bytes, &target_bytes, block_size as usize)?;
            print_diff_summary(&source, &target, &result);
            if verbose {
                print_operations(&result.delta, true);
            }
            if let Some(path) = delta {
                fs::write(path, &result.encoded)?;
            }
            if let Some(path) = html {
                let report = HtmlReport {
                    source_name: &source.to_string_lossy(),
                    target_name: &target.to_string_lossy(),
                    delta: &result.delta,
                    stats: &result.stats,
                    timings: &result.timings,
                    serialized_delta_size: result.encoded.len(),
                    benchmarks: &[],
                };
                fs::write(path, generate_html(&report)?)?;
            }
        }
        Command::Apply {
            source,
            delta,
            output,
        } => {
            let source_bytes = fs::read(&source)?;
            let delta = decode_delta(&fs::read(&delta)?)?;
            let reconstructed = apply_delta(&source_bytes, &delta)?;
            fs::write(&output, &reconstructed)?;
            println!(
                "Applied delta successfully.\nOutput size: {} bytes\nOutput: {}",
                reconstructed.len(),
                output.display()
            );
        }
        Command::Inspect { delta } => {
            let delta = decode_delta(&fs::read(delta)?)?;
            let copies = delta
                .operations
                .iter()
                .filter(|op| matches!(op, DeltaOp::Copy { .. }))
                .count();
            let data = delta
                .operations
                .iter()
                .filter(|op| matches!(op, DeltaOp::Data(_)))
                .count();
            let literals: u64 = delta
                .operations
                .iter()
                .filter_map(|op| match op {
                    DeltaOp::Data(bytes) => Some(bytes.len() as u64),
                    _ => None,
                })
                .sum();
            println!(
                "Format:          RSDD v1\nBlock size:      {}\nSource size:     {}\nTarget size:     {}\nOperations:      {}\nCOPY operations: {}\nDATA operations: {}\nLiteral bytes:   {}",
                delta.block_size,
                delta.source_size,
                delta.target_size,
                delta.operations.len(),
                copies,
                data,
                literals
            );
            print_operations(&delta, false);
        }
        Command::Benchmark {
            source,
            target,
            blocks,
            html,
        } => {
            let source_bytes = fs::read(&source)?;
            let target_bytes = fs::read(&target)?;
            let sizes = parse_block_sizes(&blocks)?;
            let rows = benchmark_block_sizes(&source_bytes, &target_bytes, &sizes)?;
            println!(
                "Block  Blocks  Reuse    Literal     Delta       SrcSHA  TgtSHA  Roll     Total"
            );
            for row in &rows {
                println!(
                    "{:<6} {:<7} {:>6.2}% {:<11} {:<11} {:<7} {:<7} {:<8} {:.3}ms",
                    row.block_size,
                    row.source_blocks,
                    row.matching_percentage,
                    human_size(row.literal_bytes),
                    human_size(row.serialized_delta_size as u64),
                    row.source_strong_hashes,
                    row.target_strong_hashes,
                    row.rolling_updates,
                    row.total_time.as_secs_f64() * 1000.0
                );
            }
            if let Some(path) = html {
                let representative = round_trip(&source_bytes, &target_bytes, sizes[0])?;
                let report = HtmlReport {
                    source_name: &source.to_string_lossy(),
                    target_name: &target.to_string_lossy(),
                    delta: &representative.delta,
                    stats: &representative.stats,
                    timings: &representative.timings,
                    serialized_delta_size: representative.encoded.len(),
                    benchmarks: &rows,
                };
                fs::write(path, generate_html(&report)?)?;
            }
        }
    }
    Ok(())
}

fn print_diff_summary(source: &Path, target: &Path, result: &RoundTrip) {
    let delta = &result.delta;
    let stats = &result.stats;
    let ratio = rsync_delta_demo::stats::percentage(result.encoded.len() as u64, delta.target_size);
    println!(
        "Source:                 {}\nTarget:                 {}\nSource size:            {} ({} bytes)\nTarget size:            {} ({} bytes)\nBlock size:             {} bytes\nSource blocks:          {}\n\nCOPY operations:        {}\nDATA operations:        {}\nReused bytes:           {}\nLiteral bytes:          {}\nMatching:               {:.2}%\nTransfer payload:       {:.2}%\nSerialized delta:       {} bytes\nDelta / target:         {:.2}%\n\nSource weak checksums:  {}\nSource SHA-256 ops:     {}\nTarget SHA-256 ops:     {}\nWeak candidate hits:    {}\nStrong comparisons:     {}\nStrong mismatches:      {}\nScan initializations:   {}\nRolling updates:        {}\n\nSignature time:         {:.3} ms\nScan time:              {:.3} ms\nSerialization time:     {:.3} ms\nReconstruction time:    {:.3} ms\n\nVerification:           PASS",
        source.display(),
        target.display(),
        human_size(delta.source_size),
        delta.source_size,
        human_size(delta.target_size),
        delta.target_size,
        delta.block_size,
        stats.source_blocks,
        stats.copy_operations,
        stats.data_operations,
        stats.reused_bytes,
        stats.literal_bytes,
        stats.matching_percentage(delta.target_size),
        stats.transfer_percentage(delta.target_size),
        result.encoded.len(),
        ratio,
        stats.source_weak_checksums,
        stats.source_strong_hashes,
        stats.target_strong_hashes,
        stats.weak_candidate_hits,
        stats.strong_candidate_comparisons,
        stats.strong_candidate_mismatches,
        stats.scan_initializations,
        stats.rolling_updates,
        result.timings.signature.as_secs_f64() * 1000.0,
        result.timings.scan.as_secs_f64() * 1000.0,
        result.timings.serialization.as_secs_f64() * 1000.0,
        result.timings.reconstruction.as_secs_f64() * 1000.0
    );
}

fn print_operations(delta: &Delta, target_ranges: bool) {
    let mut offset = 0_u64;
    for (index, operation) in delta.operations.iter().enumerate() {
        match operation {
            DeltaOp::Copy {
                block_index,
                length,
            } => println!("{index:04} COPY block={block_index} length={length}"),
            DeltaOp::Data(bytes) if target_ranges => println!(
                "{index:04} DATA length={} target={}..{}",
                bytes.len(),
                offset,
                offset + bytes.len() as u64
            ),
            DeltaOp::Data(bytes) => println!("{index:04} DATA length={}", bytes.len()),
        }
        offset += operation.len();
    }
}

fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KiB", "MiB", "GiB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.2} {}", UNITS[unit])
    }
}
