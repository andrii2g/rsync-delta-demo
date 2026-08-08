# Delta File Format

## 1. Purpose

`rsync-delta-demo` uses a deliberately small custom binary format so the generated delta has a concrete serialized size and can be inspected/applied independently.

Suggested extension:

```text
.rsdd
```

The format is local to this demo and is not compatible with rsync.

All multi-byte integers are unsigned little-endian.

---

## 2. Header

| Offset | Size | Field | Type |
|---:|---:|---|---|
| 0 | 4 | Magic | bytes |
| 4 | 1 | Version | u8 |
| 5 | 4 | Block size | u32 LE |
| 9 | 8 | Source size | u64 LE |
| 17 | 8 | Target size | u64 LE |
| 25 | 4 | Operation count | u32 LE |

Total header size:

```text
29 bytes
```

### Magic

ASCII:

```text
RSDD
```

Bytes:

```text
52 53 44 44
```

### Version

MVP:

```text
1
```

Any other version must be rejected.

### Block size

Must be greater than zero.

### Operation count

Must exactly match the number of operation records that follow.

---

## 3. COPY record

Tag:

```text
0x01
```

Layout:

| Size | Field | Type |
|---:|---|---|
| 1 | tag | u8 |
| 4 | source block index | u32 LE |
| 4 | copied length | u32 LE |

Total:

```text
9 bytes
```

Semantic form:

```text
COPY(block_index, length)
```

During apply:

```text
source_offset = block_index * block_size
```

using checked arithmetic.

Then validate:

```text
source_offset + length <= source_size
```

Recommended additional validation:

- length > 0;
- length <= block_size;
- for a non-final source block, length should equal block size;
- a shorter length is allowed only when it describes the source's final partial block.

The encoder only writes valid generated COPY operations.

---

## 4. DATA record

Tag:

```text
0x02
```

Layout:

| Size | Field | Type |
|---:|---|---|
| 1 | tag | u8 |
| 4 | literal length | u32 LE |
| N | literal bytes | bytes |

Total:

```text
5 + N bytes
```

Semantic form:

```text
DATA(bytes)
```

Generated DATA records must:

- have positive length;
- not be adjacent to another DATA record.

The decoder may accept adjacent DATA records if structurally valid, but generated deltas must not create them. It is also acceptable for the decoder to normalize or reject adjacent DATA records if documented; simplest is to preserve them and let generation enforce the invariant.

---

## 5. Example

Conceptual delta:

```text
block_size = 4
source_size = 16
target_size = 18

COPY(0, 4)
DATA("X")
COPY(1, 4)
COPY(2, 4)
DATA("Y")
COPY(3, 4)
```

Header declares six operations.

The actual binary serializer must be deterministic: encoding the same Delta value twice returns exactly the same bytes.

---

## 6. Decoder rules

Reject:

- input shorter than 29-byte header;
- wrong magic;
- unsupported version;
- block size zero;
- operation count fields that cannot be fully read;
- unknown op tag;
- truncated COPY;
- truncated DATA length;
- DATA payload shorter than declared length;
- integer conversions that overflow platform limits;
- trailing bytes after exactly `operation_count` records.

Structural decode does not have the source bytes, so COPY source-range checks are finalized by `apply_delta`.

---

## 7. Size reporting

`serialized_delta_size` is the exact encoded byte length.

It includes:

- 29-byte header;
- COPY records;
- DATA metadata;
- DATA payload.

Do not report `literal_bytes` as delta size.

Both values are useful and should be shown separately.

---

## 8. Format limits

Because operation block indexes and operation count are `u32`, reject demo inputs that would require values outside this range.

This is intentionally acceptable for the educational MVP.

No backward compatibility beyond version 1 is required yet.
