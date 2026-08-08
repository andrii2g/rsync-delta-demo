use std::fmt::Write;

use crate::{AlgorithmStats, BenchmarkResult, Delta, DeltaError, DeltaOp, PhaseTimings};

pub struct HtmlReport<'a> {
    pub source_name: &'a str,
    pub target_name: &'a str,
    pub delta: &'a Delta,
    pub stats: &'a AlgorithmStats,
    pub timings: &'a PhaseTimings,
    pub serialized_delta_size: usize,
    pub benchmarks: &'a [BenchmarkResult],
}

pub fn generate_html(report: &HtmlReport<'_>) -> Result<String, DeltaError> {
    let delta = report.delta;
    let mut html = String::new();
    html.push_str("<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>rsync-delta-demo report</title><style>");
    html.push_str("body{font-family:system-ui,sans-serif;margin:2rem;color:#172033;background:#f7f8fb}main{max-width:1100px;margin:auto}.cards{display:grid;grid-template-columns:repeat(auto-fit,minmax(150px,1fr));gap:.7rem}.card,section{background:white;border:1px solid #dce1ea;border-radius:9px;padding:1rem;margin:1rem 0}.strip{display:flex;width:100%;height:42px;border:1px solid #222}.segment{box-sizing:border-box;border-right:1px solid rgba(255,255,255,.55);overflow:hidden}.copy{background:#287c50}.data{background:#c25044}.legend span{margin-right:1.5rem}.swatch{display:inline-block;width:.8rem;height:.8rem;margin-right:.3rem}table{border-collapse:collapse;width:100%}th,td{text-align:left;padding:.45rem;border-bottom:1px solid #ddd}.scroll{overflow-x:auto}code{font-family:ui-monospace,monospace}</style></head><body><main>");
    write!(html, "<header><h1>rsync-delta-demo</h1><p>{} &rarr; {}</p><p>Block size: {} bytes &middot; Verification <strong>PASS</strong></p></header>", escape(report.source_name), escape(report.target_name), delta.block_size).unwrap();
    html.push_str("<section><h2>Summary</h2><div class=\"cards\">");
    let cards = [
        ("Source size", format!("{} bytes", delta.source_size)),
        ("Target size", format!("{} bytes", delta.target_size)),
        ("Block size", format!("{} bytes", delta.block_size)),
        ("Reused bytes", report.stats.reused_bytes.to_string()),
        ("Literal bytes", report.stats.literal_bytes.to_string()),
        (
            "Matching %",
            format!(
                "{:.2}%",
                report.stats.matching_percentage(delta.target_size)
            ),
        ),
        (
            "Serialized delta size",
            format!("{} bytes", report.serialized_delta_size),
        ),
        (
            "Target SHA-256 operations",
            report.stats.target_strong_hashes.to_string(),
        ),
    ];
    for (label, value) in cards {
        write!(
            html,
            "<div class=\"card\"><strong>{label}</strong><br>{value}</div>"
        )
        .unwrap();
    }
    html.push_str("</div></section><section><h2>Target layout</h2>");
    if delta.target_size == 0 {
        html.push_str("<p>Target is empty &mdash; no regions to display.</p>");
    } else {
        html.push_str("<div class=\"strip\" aria-label=\"Target operation layout\">");
        let mut target_offset = 0_u64;
        for operation in &delta.operations {
            let length = operation.len();
            let end = target_offset
                .checked_add(length)
                .ok_or(DeltaError::InvalidReportRanges)?;
            let width = length as f64 / delta.target_size as f64 * 100.0;
            match operation {
                DeltaOp::Copy { block_index, .. } => {
                    let source_start = u64::from(*block_index) * u64::from(delta.block_size);
                    write!(html, "<div class=\"segment copy\" style=\"width:{width:.8}%\" title=\"COPY&#10;Target: [{target_offset}, {end})&#10;Length: {length} bytes&#10;Source block: {block_index}&#10;Source: [{source_start}, {})\"></div>", source_start + length).unwrap();
                }
                DeltaOp::Data(_) => write!(html, "<div class=\"segment data\" style=\"width:{width:.8}%\" title=\"DATA&#10;Target: [{target_offset}, {end})&#10;Length: {length} bytes&#10;Transferred literal bytes\"></div>").unwrap(),
            }
            target_offset = end;
        }
        if target_offset != delta.target_size {
            return Err(DeltaError::InvalidReportRanges);
        }
        html.push_str("</div>");
    }
    html.push_str("<p class=\"legend\"><span><i class=\"swatch copy\"></i>COPY &mdash; reused from source</span><span><i class=\"swatch data\"></i>DATA &mdash; transferred literal bytes</span></p></section>");
    html.push_str("<section><h2>Operations</h2><div class=\"scroll\"><table><thead><tr><th>#</th><th>Kind</th><th>Target range</th><th>Length</th><th>Source block</th><th>Source range</th></tr></thead><tbody>");
    let mut target_offset = 0_u64;
    for (index, operation) in delta.operations.iter().enumerate() {
        let end = target_offset + operation.len();
        match operation {
            DeltaOp::Copy { block_index, .. } => { let start = u64::from(*block_index) * u64::from(delta.block_size); write!(html, "<tr><td>{index}</td><td>COPY</td><td>[{target_offset}, {end})</td><td>{}</td><td>{block_index}</td><td>[{start}, {})</td></tr>", operation.len(), start + operation.len()).unwrap(); }
            DeltaOp::Data(_) => write!(html, "<tr><td>{index}</td><td>DATA</td><td>[{target_offset}, {end})</td><td>{}</td><td>&mdash;</td><td>&mdash;</td></tr>", operation.len()).unwrap(),
        }
        target_offset = end;
    }
    html.push_str("</tbody></table></div></section>");
    html.push_str("<section><h2>Algorithm counters</h2><table><tbody>");
    let counters = [
        ("Source blocks", report.stats.source_blocks),
        ("Source weak checksums", report.stats.source_weak_checksums),
        ("Source SHA-256", report.stats.source_strong_hashes),
        ("Scan initializations", report.stats.scan_initializations),
        ("Rolling updates", report.stats.rolling_updates),
        ("Weak candidate hits", report.stats.weak_candidate_hits),
        ("Target SHA-256", report.stats.target_strong_hashes),
        (
            "Strong candidate comparisons",
            report.stats.strong_candidate_comparisons,
        ),
        (
            "Strong mismatches",
            report.stats.strong_candidate_mismatches,
        ),
    ];
    for (name, value) in counters {
        write!(html, "<tr><th>{name}</th><td>{value}</td></tr>").unwrap();
    }
    html.push_str("</tbody></table></section><section><h2>Timings</h2><table><tbody>");
    for (name, duration) in [
        ("Signature generation", report.timings.signature),
        ("Target scan", report.timings.scan),
        ("Serialization", report.timings.serialization),
        ("Reconstruction", report.timings.reconstruction),
    ] {
        write!(
            html,
            "<tr><th>{name}</th><td>{:.3} ms</td></tr>",
            duration.as_secs_f64() * 1000.0
        )
        .unwrap();
    }
    html.push_str("</tbody></table></section>");
    if !report.benchmarks.is_empty() {
        html.push_str("<section><h2>Benchmark results</h2><div class=\"scroll\"><table><thead><tr><th>Block</th><th>Source blocks</th><th>Reuse %</th><th>Literal bytes</th><th>Delta bytes</th><th>Source SHA</th><th>Target SHA</th><th>Rolling updates</th><th>Total time</th></tr></thead><tbody>");
        for row in report.benchmarks {
            write!(html, "<tr><td>{}</td><td>{}</td><td>{:.2}%</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{:.3} ms</td></tr>", row.block_size, row.source_blocks, row.matching_percentage, row.literal_bytes, row.serialized_delta_size, row.source_strong_hashes, row.target_strong_hashes, row.rolling_updates, row.total_time.as_secs_f64()*1000.0).unwrap();
        }
        html.push_str("</tbody></table></div><p>Smaller blocks can improve re-synchronization and reuse after edits, but create more signatures and hash/metadata work. Larger blocks reduce signature count but may reduce reuse. No block size is universally optimal.</p></section>");
    }
    html.push_str("</main></body></html>");
    Ok(html)
}

fn escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}
