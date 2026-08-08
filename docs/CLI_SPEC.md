# CLI Specification

## Binary

```bash
rsync-delta-demo
```

Use `clap` derive.

---

## Global behavior

- Human-readable normal output goes to stdout.
- Errors go to stderr.
- Invalid arguments and execution errors return non-zero.
- File contents are binary.
- File paths may be non-UTF-8 on Unix internally; where a path must be shown in HTML or output, use a safe lossy display representation.
- Timings may vary; all non-timing algorithm results should be deterministic.

---

## `diff`

Generate a delta from source and target, verify it, optionally save delta and HTML.

```bash
rsync-delta-demo diff <SOURCE> <TARGET> [OPTIONS]
```

Arguments:

```text
<SOURCE>   Base file already available to receiver
<TARGET>   Desired modified file
```

Options:

```text
-b, --block-size <BYTES>    Source block size [default: 1024]
-d, --delta <PATH>          Write encoded .rsdd delta
    --html <PATH>           Write self-contained HTML report
-v, --verbose               Print operation trace
```

Validation:

- block size > 0;
- value fits supported format;
- source and target files readable;
- output parent errors are reported normally.

Required workflow:

1. read source/target;
2. build signatures;
3. generate delta;
4. encode delta to determine real serialized size;
5. reconstruct from source + in-memory delta;
6. verify exact equality;
7. only then print PASS;
8. save requested outputs.

Recommended summary:

```text
Source:                 examples/source.txt
Target:                 examples/target.txt
Source size:            4.00 KiB (4096 bytes)
Target size:            4.10 KiB (4198 bytes)
Block size:             256 bytes
Source blocks:          16

COPY operations:        14
DATA operations:        3
Reused bytes:           3584
Literal bytes:          614
Matching:               85.37%
Transfer payload:       14.63%
Serialized delta:       784 bytes
Delta / target:         18.68%

Source SHA-256 ops:     16
Target SHA-256 ops:     21
Weak candidate hits:    21
Rolling updates:        571

Verification:           PASS
```

Values above are formatting examples only, not expected fixture values.

Verbose operation format:

```text
0000 COPY block=0 length=256
0001 COPY block=1 length=256
0002 DATA length=17 target=512..528
...
```

---

## `apply`

Apply an existing delta.

```bash
rsync-delta-demo apply <SOURCE> <DELTA> <OUTPUT>
```

Arguments:

```text
<SOURCE>   Base/source file
<DELTA>    Encoded .rsdd file
<OUTPUT>   Reconstructed output path
```

Workflow:

1. read source;
2. read/decode delta;
3. apply with strict bounds checks;
4. write output.

Output:

```text
Applied delta successfully.
Output size: 4198 bytes
Output: artifacts/reconstructed.bin
```

Do not claim target verification here because the original target file is not an input to `apply`.

---

## `inspect`

Decode and display a delta without applying it.

```bash
rsync-delta-demo inspect <DELTA>
```

Summary:

```text
Format:          RSDD v1
Block size:      1024
Source size:     100000
Target size:     100123
Operations:      117
COPY operations: 102
DATA operations: 15
Literal bytes:   5231
```

Then operation list:

```text
0000 COPY block=0 length=1024
0001 COPY block=1 length=1024
0002 DATA length=91
0003 COPY block=3 length=1024
```

`inspect` must reject malformed deltas.

---

## `benchmark`

Compare block sizes on the same source/target pair.

```bash
rsync-delta-demo benchmark <SOURCE> <TARGET> [OPTIONS]
```

Options:

```text
    --blocks <LIST>     Comma-separated byte sizes
                        [default: 64,128,256,512,1024,2048,4096,8192]
    --html <PATH>       Optional HTML report containing benchmark table
```

Rules:

- parse positive integers;
- reject zero;
- sort ascending;
- remove duplicates;
- at least one block size required.

For each row, complete a full verified round trip.

Suggested table:

```text
Block  Blocks  Reuse   Literal  Delta    SrcSHA  TgtSHA  Roll    Total
64     1563    96.2%   3.8KiB   5.1KiB  1563    212     9401    2.1ms
256     391    93.0%   7.0KiB   7.9KiB   391     61     8702    1.4ms
1024     98    81.4%  18.6KiB  18.9KiB    98     22     7140    1.1ms
```

Again, shown values are illustrative.

If one benchmark row fails reconstruction, the entire command must fail.

---

## Human-readable sizes

Implement a tiny helper rather than adding a dependency.

Use binary units:

```text
B
KiB
MiB
GiB
```

Always retain exact byte counts where ambiguity matters.

---

## Exit behavior

Suggested:

```text
0 success
2 CLI parse error (clap default behavior is acceptable)
1 execution/data error
```

No custom complex exit-code taxonomy is needed for the MVP.
