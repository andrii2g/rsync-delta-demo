# Algorithm Specification

## 1. Purpose

This document defines the algorithmic behavior for `rsync-delta-demo`.

The implementation demonstrates delta matching between a source/base byte sequence and a modified target byte sequence using:

- fixed source blocks;
- a cheap rolling weak checksum;
- SHA-256 strong verification;
- `COPY` and `DATA` delta operations.

Correctness means that applying the generated delta to the original source reproduces the target byte-for-byte.

---

## 2. Source block signatures

Given source length `S` and positive block size `B`:

```text
block 0 = source[0 .. min(B, S)]
block 1 = source[B .. min(2B, S)]
...
```

The last block may be shorter than `B`.

For each block record:

```text
index
source offset
length
weak checksum
SHA-256
```

Lookup key:

```text
(length, weak checksum)
```

The length is part of the lookup key.

---

## 3. Weak checksum

For a window containing `n` bytes:

```text
x0, x1, ..., x(n-1)
```

define:

```text
M = 65536

a = (x0 + x1 + ... + x(n-1)) mod M

b = (
      n*x0
    + (n-1)*x1
    + ...
    + 1*x(n-1)
    ) mod M

weak = (b << 16) | a
```

Each byte is interpreted as its unsigned value `0..255`.

### Rolling update

Move one position:

```text
old window: [old, ..., last]
new window: [..., last, new]
```

Then:

```text
a' = (a - old + new) mod M
b' = (b - n*old + a') mod M
```

The packed checksum is:

```text
weak' = (b' << 16) | a'
```

Implement modulo behavior with wrapping/masking clearly. A reference full-recalculation implementation is encouraged for tests.

---

## 4. Why SHA-256 is still required

Weak checksums can collide.

Therefore:

```text
weak match != content match
```

The weak checksum identifies candidate source blocks.

For a target window with candidate source signatures:

1. calculate target SHA-256 once;
2. compare it to candidate SHA-256 values;
3. only a strong match permits `COPY`.

If no weak candidate exists, do not calculate SHA-256 for that target window.

---

## 5. Target scanning

Let `cursor` initially be zero.

Maintain a pending literal byte buffer.

At each cursor:

1. try to match a full block-size window if enough target bytes remain;
2. if no full-size strong match exists, try the source final-partial-block length if:
   - such a distinct length exists;
   - enough target bytes remain;
3. if a match exists:
   - flush pending DATA;
   - emit COPY;
   - advance by matched length;
   - reinitialize rolling states;
4. otherwise:
   - append `target[cursor]` to pending DATA;
   - advance cursor by one;
   - roll valid checksum states by one byte.

At target end, flush pending DATA.

### Deterministic precedence

At one cursor:

1. prefer full block length over partial block length;
2. within a candidate bucket, prefer lowest source block index.

---

## 6. Example

Source with block size 4:

```text
AAAABBBBCCCCDDDD
```

Source blocks:

```text
0: AAAA
1: BBBB
2: CCCC
3: DDDD
```

Target:

```text
AAAAXBBBBCCCCYDDDD
```

Expected conceptual delta:

```text
COPY(0)
DATA("X")
COPY(1)
COPY(2)
DATA("Y")
COPY(3)
```

A fixed-offset-only comparison would lose synchronization after the insertion. The one-byte rolling scan can rediscover `BBBB`.

---

## 7. Partial final block example

Block size:

```text
4
```

Source:

```text
AAAABBBBCC
```

Signatures:

```text
block 0 length 4: AAAA
block 1 length 4: BBBB
block 2 length 2: CC
```

Target:

```text
XXAAAABBBBCCYY
```

The partial-block signature length `2` may be found at the shifted target position and emitted as:

```text
DATA("XX")
COPY(0)
COPY(1)
COPY(2)
DATA("YY")
```

The scanner needs at most two distinct rolling window lengths in this MVP.

---

## 8. Duplicate source blocks

Source:

```text
AAAABBBBAAAABBBB
```

A target `AAAA` may match source block 0 or 2.

Choose block 0 because it has the lowest index.

This does not change reconstructed bytes but makes the delta deterministic and tests stable.

---

## 9. DATA aggregation

For target bytes not represented by source blocks:

Incorrect:

```text
DATA("x")
DATA("y")
DATA("z")
```

Correct:

```text
DATA("xyz")
```

A generated delta must never contain adjacent `DATA` operations.

---

## 10. Complexity model

Let:

- `S` = source byte count;
- `T` = target byte count;
- `B` = main block size;
- `C` = number of target positions with a weak candidate;
- `K` = cost of SHA-256 over a candidate window.

Source signatures:

```text
O(S)
```

Primary target weak scanning:

```text
O(T)
```

because each one-byte shift updates the weak checksum in O(1).

Strong verification:

```text
O(C * K)
```

not:

```text
O(T * K)
```

assuming weak filtering removes most windows.

The secondary partial-block rolling state also remains linear and exists for at most one additional window length.

---

## 11. Counters that demonstrate the algorithm

The program should expose:

```text
source weak checksum calculations
source SHA-256 calculations
scan checksum initializations
rolling checksum updates
weak candidate hits
target SHA-256 calculations
strong candidate comparisons
strong mismatches
```

The educational result is strongest when:

```text
target SHA-256 calculations << scanned target positions
```

while the target still reconstructs exactly.

---

## 12. Forbidden shortcuts

Do not:

- hash every target window with SHA-256;
- recalculate the full weak checksum for every adjacent target position;
- accept weak matches without SHA-256;
- treat files as text;
- compare only blocks at identical offsets;
- drop the final partial source block;
- emit one DATA per unmatched byte.

Any of these defeats a core learning objective.
