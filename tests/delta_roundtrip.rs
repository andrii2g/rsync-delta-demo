use std::time::Duration;

use rsync_delta_demo::html::{HtmlReport, generate_html};
use rsync_delta_demo::{
    AlgorithmStats, BlockSignature, Delta, DeltaOp, PhaseTimings, SignatureTable, apply_delta,
    benchmark_block_sizes, build_signatures, create_delta, encode_delta, parse_block_sizes, sha256,
};

fn generate(source: &[u8], target: &[u8], block_size: usize) -> (Delta, AlgorithmStats) {
    let mut stats = AlgorithmStats::default();
    let signatures = build_signatures(source, block_size, &mut stats).unwrap();
    let delta = create_delta(&signatures, target, &mut stats).unwrap();
    assert_eq!(apply_delta(source, &delta).unwrap(), target);
    assert!(
        !delta
            .operations
            .windows(2)
            .any(|pair| matches!((&pair[0], &pair[1]), (DeltaOp::Data(_), DeltaOp::Data(_))))
    );
    assert_eq!(
        stats.reused_bytes + stats.literal_bytes,
        target.len() as u64
    );
    (delta, stats)
}

#[test]
fn signatures_cover_empty_exact_partial_large_and_duplicates() {
    let mut stats = AlgorithmStats::default();
    assert!(
        build_signatures(b"", 4, &mut stats)
            .unwrap()
            .blocks
            .is_empty()
    );
    assert_eq!(stats, AlgorithmStats::default());
    let mut stats = AlgorithmStats::default();
    let exact = build_signatures(b"AAAABBBBCCCCDDDD", 4, &mut stats).unwrap();
    assert_eq!(
        exact
            .blocks
            .iter()
            .map(|b| (b.offset, b.length))
            .collect::<Vec<_>>(),
        vec![(0, 4), (4, 4), (8, 4), (12, 4)]
    );
    assert_eq!(stats.source_blocks, 4);
    assert_eq!(stats.source_weak_checksums, 4);
    assert_eq!(stats.source_strong_hashes, 4);
    let mut stats = AlgorithmStats::default();
    let partial = build_signatures(b"AAAABBBBCC", 4, &mut stats).unwrap();
    assert_eq!(partial.blocks[2].offset, 8);
    assert_eq!(partial.blocks[2].length, 2);
    let mut stats = AlgorithmStats::default();
    assert_eq!(
        build_signatures(b"abc", 4096, &mut stats).unwrap().blocks[0].length,
        3
    );
    let mut stats = AlgorithmStats::default();
    let duplicate = build_signatures(b"AAAAAAAA", 4, &mut stats).unwrap();
    let first = &duplicate.blocks[0];
    assert_eq!(
        duplicate
            .candidates(4, first.weak)
            .iter()
            .map(|b| b.index)
            .collect::<Vec<_>>(),
        vec![0, 1]
    );
}

#[test]
fn delta_cases_reconstruct_and_have_expected_semantics() {
    assert!(generate(b"", b"", 4).0.operations.is_empty());
    assert_eq!(
        generate(b"", b"\0\xff\x80", 4).0.operations,
        vec![DeltaOp::Data(vec![0, 255, 128])]
    );
    assert!(generate(b"AAAA", b"", 4).0.operations.is_empty());
    let (exact, stats) = generate(b"AAAABBBB", b"AAAABBBB", 4);
    assert!(
        exact
            .operations
            .iter()
            .all(|op| matches!(op, DeltaOp::Copy { .. }))
    );
    assert_eq!(stats.literal_bytes, 0);
    assert_eq!(stats.matching_percentage(8), 100.0);
    assert_eq!(
        generate(b"AAAABBBBCCCC", b"AAAAXBBBBCCCC", 4).0.operations,
        vec![
            DeltaOp::Copy {
                block_index: 0,
                length: 4
            },
            DeltaOp::Data(b"X".to_vec()),
            DeltaOp::Copy {
                block_index: 1,
                length: 4
            },
            DeltaOp::Copy {
                block_index: 2,
                length: 4
            }
        ]
    );
    assert_eq!(
        generate(b"AAAABBBBCCCC", b"AAAACCCC", 4).0.operations.len(),
        2
    );
    assert_eq!(
        generate(b"AAAABBBBCCCC", b"AAAAXXXXCCCC", 4).0.operations[1],
        DeltaOp::Data(b"XXXX".to_vec())
    );
    let (shift, shifted_stats) = generate(b"AAAABBBBCCCC", b"XYZAAAABBBBCCCC", 4);
    assert!(matches!(shift.operations[0], DeltaOp::Data(_)));
    assert_eq!(shifted_stats.reused_bytes, 12);
    assert!(shifted_stats.rolling_updates > 0);
    assert!(shifted_stats.scan_initializations < 4);
    assert!(matches!(
        generate(b"AAAABBBB", b"AAAABBBBtail", 4)
            .0
            .operations
            .last(),
        Some(DeltaOp::Data(_))
    ));
    assert_eq!(
        generate(b"AAAABBBBCC", b"XXAAAABBBBCCYY", 4).1.reused_bytes,
        10
    );
    assert_eq!(
        generate(b"AAAABBBB", b"AAA", 4).0.operations,
        vec![DeltaOp::Data(b"AAA".to_vec())]
    );
    assert_eq!(generate(b"AAAAXXXX", b"BBBBYYYY", 4).0.operations.len(), 1);
    let binary = [0, 255, 128, 0xc3, 0x28, 1, 2, 3];
    generate(&binary, &[9, 0, 255, 128, 0xc3, 0x28, 1, 2, 3, 10], 4);
    let duplicate = generate(b"AAAABBBBAAAA", b"AAAA", 4).0;
    assert_eq!(
        duplicate.operations,
        vec![DeltaOp::Copy {
            block_index: 0,
            length: 4
        }]
    );
}

#[test]
fn weak_collision_is_strongly_rejected_and_digest_is_reused() {
    let target = b"GOOD";
    let weak = rsync_delta_demo::checksum::RollingChecksum::from_window(target).value();
    let blocks = vec![
        BlockSignature {
            index: 0,
            offset: 0,
            length: 4,
            weak,
            strong: sha256(b"BAD!"),
        },
        BlockSignature {
            index: 1,
            offset: 4,
            length: 4,
            weak,
            strong: sha256(target),
        },
    ];
    let table = SignatureTable::from_blocks(4, 8, blocks).unwrap();
    let mut stats = AlgorithmStats::default();
    let delta = create_delta(&table, target, &mut stats).unwrap();
    assert_eq!(
        delta.operations,
        vec![DeltaOp::Copy {
            block_index: 1,
            length: 4
        }]
    );
    assert_eq!(stats.weak_candidate_hits, 1);
    assert_eq!(stats.target_strong_hashes, 1);
    assert_eq!(stats.strong_candidate_comparisons, 2);
    assert_eq!(stats.strong_candidate_mismatches, 1);
}

#[test]
fn hash_economy_and_reconstruction_errors() {
    let (_, stats) = generate(b"AAAABBBB", b"xxxxxxxxxxxxxxxx", 4);
    assert!(stats.target_strong_hashes < 13);
    let invalid = [
        Delta {
            block_size: 0,
            source_size: 4,
            target_size: 0,
            operations: vec![],
        },
        Delta {
            block_size: 4,
            source_size: 5,
            target_size: 0,
            operations: vec![],
        },
        Delta {
            block_size: 4,
            source_size: 4,
            target_size: 4,
            operations: vec![DeltaOp::Copy {
                block_index: u32::MAX,
                length: 4,
            }],
        },
        Delta {
            block_size: 4,
            source_size: 4,
            target_size: 4,
            operations: vec![DeltaOp::Copy {
                block_index: 0,
                length: 0,
            }],
        },
        Delta {
            block_size: 4,
            source_size: 4,
            target_size: 3,
            operations: vec![DeltaOp::Data(vec![1, 2, 3, 4])],
        },
        Delta {
            block_size: 4,
            source_size: 4,
            target_size: 5,
            operations: vec![DeltaOp::Data(vec![1, 2, 3, 4])],
        },
    ];
    for delta in invalid {
        assert!(apply_delta(b"AAAA", &delta).is_err());
    }
}

#[test]
fn benchmark_parsing_verification_and_html_contract() {
    assert_eq!(parse_block_sizes("16,4,16,8").unwrap(), vec![4, 8, 16]);
    assert!(parse_block_sizes("").is_err());
    assert!(parse_block_sizes("0,4").is_err());
    assert!(parse_block_sizes("x").is_err());
    let source = b"AAAABBBBCCCC";
    let target = b"XXAAAABBBBCCCCYY";
    let rows = benchmark_block_sizes(source, target, &[2, 4]).unwrap();
    assert_eq!(rows.len(), 2);
    let (delta, stats) = generate(source, target, 4);
    let timing = PhaseTimings {
        signature: Duration::from_millis(1),
        scan: Duration::from_millis(2),
        serialization: Duration::from_millis(3),
        reconstruction: Duration::from_millis(4),
    };
    let encoded = encode_delta(&delta).unwrap();
    let html = generate_html(&HtmlReport {
        source_name: "<&\"'",
        target_name: ">",
        delta: &delta,
        stats: &stats,
        timings: &timing,
        serialized_delta_size: encoded.len(),
        benchmarks: &rows,
    })
    .unwrap();
    assert!(html.contains("<!doctype html>"));
    assert!(html.contains("COPY &mdash; reused"));
    assert!(html.contains("DATA &mdash; transferred"));
    assert!(html.contains("Target range"));
    assert!(html.contains("Benchmark results"));
    assert!(html.contains("&lt;&amp;&quot;&#39;"));
    let no_bench = generate_html(&HtmlReport {
        source_name: "s",
        target_name: "t",
        delta: &delta,
        stats: &stats,
        timings: &timing,
        serialized_delta_size: encoded.len(),
        benchmarks: &[],
    })
    .unwrap();
    assert!(!no_bench.contains("Benchmark results"));
}
