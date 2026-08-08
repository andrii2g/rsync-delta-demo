# HTML Report Specification

## 1. Goal

Generate a single HTML file that visually answers:

> Which target bytes were reused from the source, and which bytes had to be transferred as literal DATA?

No server is needed.

---

## 2. Packaging

The report must be:

- self-contained;
- UTF-8;
- usable by opening the file directly;
- inline CSS;
- no CDN;
- no external fonts;
- no third-party JS;
- preferably no JavaScript at all.

Use standard HTML/CSS and native `title` tooltips.

---

## 3. Required sections

### Header

Display:

```text
rsync-delta-demo
Source → Target
Block size
Verification PASS
```

Use escaped display names.

### Summary cards

Required:

- Source size
- Target size
- Block size
- Reused bytes
- Literal bytes
- Matching %
- Serialized delta size
- Target SHA-256 operations

### Target layout

Create one horizontal operation strip representing target bytes from offset 0 to target length.

Each delta operation becomes a segment with width proportional to its length:

```text
segment_width_percent = op_length / target_size * 100
```

Suggested CSS classes:

```text
.segment.copy
.segment.data
```

Do not require specific colors in the code contract, but visually differentiate the two classes clearly.

For zero-length target, render an explicit:

```text
Target is empty — no regions to display.
```

message.

### Legend

Required labels:

```text
COPY — reused from source
DATA — transferred literal bytes
```

### Operation table

Columns:

```text
#
Kind
Target range
Length
Source block
Source range
```

For DATA, source fields show `—`.

Target range convention should be half-open:

```text
[start, end)
```

### Algorithm counters

Display:

- source blocks;
- source weak checksums;
- source SHA-256;
- scan initializations;
- rolling updates;
- weak candidate hits;
- target SHA-256;
- strong candidate comparisons;
- strong mismatches.

### Timings

Display available phases:

- signature generation;
- target scan;
- serialization;
- reconstruction.

Label time units.

### Benchmark table

When benchmark results are supplied, include:

```text
Block
Source blocks
Reuse %
Literal bytes
Delta bytes
Source SHA
Target SHA
Rolling updates
Total time
```

---

## 4. Segment tooltip

Each operation segment must have a readable tooltip.

COPY example:

```text
COPY
Target: [4096, 5120)
Length: 1024 bytes
Source block: 4
Source: [4096, 5120)
```

DATA example:

```text
DATA
Target: [5120, 5141)
Length: 21 bytes
Transferred literal bytes
```

A multi-line `title` attribute is acceptable.

---

## 5. Target offsets

HTML generation should derive target offsets from operation order:

```text
target_offset starts at 0

COPY length L:
    operation target range = [target_offset, target_offset + L)
    target_offset += L

DATA bytes length L:
    same range logic
```

At end:

```text
target_offset == target_size
```

If not, report an internal error rather than generating a misleading report.

---

## 6. HTML escaping

Escape at least:

```text
&  -> &amp;
<  -> &lt;
>  -> &gt;
"  -> &quot;
'  -> &#39;
```

Escape source and target display names and any future user-provided strings.

Delta bytes themselves are not rendered as arbitrary text in the report.

---

## 7. Accessibility/readability

Use:

- semantic headings;
- table headers;
- sufficient visual distinction between COPY and DATA;
- visible text labels, not color alone;
- responsive horizontal scrolling for large tables;
- system font stack.

Avoid excessive animation.

---

## 8. No visualization distortion

Do not set a minimum percentage width on each operation segment because that would distort target proportions.

Very small segments may be hard to see. The operation table remains the precise representation.

A thin border may help distinguish adjacent operations without changing semantic width significantly.

---

## 9. Benchmark interpretation note

Include a small explanatory note:

- smaller blocks can improve re-synchronization/reuse after small edits;
- smaller blocks also create more source signatures and metadata/hash work;
- larger blocks reduce signature count but can reduce reuse after shifts/edits.

Do not claim one universally optimal block size.

---

## 10. File naming

If `--html` is supplied, create exactly the requested path.

The CLI should not launch a browser automatically.
