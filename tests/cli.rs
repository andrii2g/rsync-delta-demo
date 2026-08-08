use std::fs;
use std::process::Command;

#[test]
fn diff_apply_inspect_benchmark_and_invalid_inputs() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("source.bin");
    let target = dir.path().join("target.bin");
    let delta = dir.path().join("change.rsdd");
    let html = dir.path().join("report.html");
    let output = dir.path().join("output.bin");
    fs::write(&source, b"AAAABBBBCCCC").unwrap();
    fs::write(&target, b"XAAAABBBBCCCCY").unwrap();
    let bin = env!("CARGO_BIN_EXE_rsync-delta-demo");
    let diff = Command::new(bin)
        .args([
            "diff",
            source.to_str().unwrap(),
            target.to_str().unwrap(),
            "--block-size",
            "4",
            "--delta",
            delta.to_str().unwrap(),
            "--html",
            html.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        diff.status.success(),
        "{}",
        String::from_utf8_lossy(&diff.stderr)
    );
    let stdout = String::from_utf8_lossy(&diff.stdout);
    assert!(stdout.contains("Verification:"));
    assert!(stdout.contains("PASS"));
    assert!(delta.exists());
    assert!(html.exists());
    let inspect = Command::new(bin)
        .args(["inspect", delta.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(inspect.status.success());
    let text = String::from_utf8_lossy(&inspect.stdout);
    assert!(text.contains("RSDD v1"));
    assert!(text.contains("Operations:"));
    assert!(text.contains("COPY"));
    let apply = Command::new(bin)
        .args([
            "apply",
            source.to_str().unwrap(),
            delta.to_str().unwrap(),
            output.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(apply.status.success());
    assert_eq!(fs::read(output).unwrap(), fs::read(&target).unwrap());
    let benchmark = Command::new(bin)
        .args([
            "benchmark",
            source.to_str().unwrap(),
            target.to_str().unwrap(),
            "--blocks",
            "2,4",
        ])
        .output()
        .unwrap();
    assert!(benchmark.status.success());
    let text = String::from_utf8_lossy(&benchmark.stdout);
    assert!(text.lines().any(|l| l.starts_with("2 ")));
    assert!(text.lines().any(|l| l.starts_with("4 ")));
    assert!(
        !Command::new(bin)
            .args([
                "diff",
                source.to_str().unwrap(),
                target.to_str().unwrap(),
                "--block-size",
                "0"
            ])
            .status()
            .unwrap()
            .success()
    );
    assert!(
        !Command::new(bin)
            .args(["diff", "missing", target.to_str().unwrap()])
            .status()
            .unwrap()
            .success()
    );
    let bad = dir.path().join("bad.rsdd");
    fs::write(&bad, b"bad").unwrap();
    assert!(
        !Command::new(bin)
            .args(["inspect", bad.to_str().unwrap()])
            .status()
            .unwrap()
            .success()
    );
}
