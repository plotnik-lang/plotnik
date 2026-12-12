# Kind IDs

- [Kinds and groups](#kinds-and-groups)
- [Encoding](#encoding)
  - [Anonymous kinds](#anonymous-kinds)
    - [Inline encoding](#inline-encoding)
    - [Indexed encoding](#indexed-encoding)
  - [Named kinds](#named-kinds)
  - [Special values](#special-values)
- [Matching](#matching)
- [Allocating anonymous indices](#allocating-anonymous-indices)
  - [Inputs and validation](#inputs-and-validation)
  - [Assigning indices](#assigning-indices)
    - [Pass 1: Assign free defaults](#pass-1-assign-free-defaults)
    - [Pass 2: Resolve collisions](#pass-2-resolve-collisions)
  - [Validating the result](#validating-the-result)

## Kinds and groups

Each node kind has one 16-bit ID across all grammars. The kind registry records the mapping between kinds and IDs. Each grammar exposes the IDs of the kinds it uses, and compiled queries compare those IDs directly.

The compiler resolves each query against one grammar. Grammars that share a kind ID can define different fields and children for that kind.

Named kinds describe constructs such as `id` and `str`. An anonymous kind takes its ID from the name the grammar declares, such as `if` or `+`. A named `id` node whose source text is `if` still has the `id` kind.

A [kind group](../reference.md#kind-groups) contains named kinds that represent different forms of one construct. Groups cannot contain other groups. A named kind is either ungrouped or a member of exactly one group.

Each group occupies a block of 32 or 128 IDs. The first ID, the **group base**, identifies the group's **plain kind**. Each specialized kind has its own ID in the same block. Members can have different fields and children.

For example, an exact test with the base ID of the `str` group matches only the plain kind `str`. A group test with the same ID matches every member, including specializations such as `str/regular` and `str/raw`. The grammar need not emit the plain kind for a group test to match.

## Encoding

An ID is an unsigned 16-bit integer. The layouts below run from bit 15 (most significant) to bit 0 (least significant). All ranges include both endpoints.

| Bit layout          | Encoding            |
| ------------------- | ------------------- |
| `0aaaaaaa 0bbbbbbb` | Anonymous, inline   |
| `0hhhhhhh 1lllllll` | Anonymous, indexed  |
| `10iiiiiiiiiiiiii`  | Named, ungrouped    |
| `110ggggggggmmmmm`  | Named, 32-ID block  |
| `111ggggggmmmmmmm`  | Named, 128-ID block |

Anonymous IDs have bit 15 clear. Bit 7 is clear for inline names and set for indexed names. Named IDs have bit 15 set. Their prefix distinguishes ungrouped kinds from the two block sizes. Some bit patterns are unused or reserved for [special values](#special-values).

### Anonymous kinds

Use the decoded name declared by the grammar. Quoting and escape syntax are not part of the name. Encode the exact sequence of Unicode scalar values as UTF-8. Reject malformed Unicode instead of substituting replacement characters.

Preserve every character, including NUL and U+FEFF. Do not normalize, case-fold or trim the name. Do not add bytes, such as a terminator, byte order mark or length prefix. Identical UTF-8 bytes identify the same anonymous kind across grammars.

To look up a registered anonymous name:

- Use [inline encoding](#inline-encoding) if the name has one or two UTF-8 bytes and each byte is in `0x01..0x7F` (nonzero ASCII).
- Use [indexed encoding](#indexed-encoding) for every other name, including the empty string. If the name has an exception, use the index it specifies. Otherwise use the default index. Pack the index to obtain the ID.

Hashing and [index allocation](#allocating-anonymous-indices) take place during registry and grammar generation. Matching uses the emitted IDs directly.

#### Inline encoding

For a one-byte name, set `a` to zero and `b` to the byte. For a two-byte name, set `a` to the first byte and `b` to the second:

```text
id = (a << 8) | b
```

| Name | ID       |
| ---- | -------- |
| `+`  | `0x002B` |
| `->` | `0x2D3E` |
| `if` | `0x6966` |

In an inline ID, `a = 0` indicates a one-byte name. The byte `b` is always nonzero. The inline layout has 16,384 bit patterns. Those with `b = 0` are unused except for the end symbol `0x0000`.

#### Indexed encoding

All grammars share a pool of 16,384 indices, from 0 through `0x3FFF`. An indexed name's **default index** is the first 14 bits of its SHA-256 digest, read as an unsigned integer. Here `d` contains the 32 digest bytes in standard order:

```text
d = SHA-256(UTF-8(name))
default_index = ((d[0] << 8) | d[1]) >> 2
```

If allocation assigns a different index, the registry records an **exception** for that name. The exception stores the assigned index, not the packed ID.

To pack the assigned index `i`, put its high seven bits in `h` and its low seven bits in `l`. Set bit 7 between the two fields. The following formulas pack and unpack the index:

```text
id = ((i >> 7) << 8) | 0x0080 | (i & 0x7F)
i  = (((id >> 8) & 0x7F) << 7) | (id & 0x7F)
```

For example, `for` has UTF-8 bytes `66 6F 72`. Its SHA-256 digest begins `10 C2`, so its default index is `0x0430`. If `for` has no exception, its ID is `0x08B0`.

| Index | ID       |
| ----- | -------- |
| 0     | `0x0080` |
| 127   | `0x00FF` |
| 128   | `0x0180` |
| 16383 | `0x7FFF` |

Index zero encodes as `0x0080`, distinct from the end symbol `0x0000`. The IDs jump from `0x00FF` to `0x0180` because the intervening bit patterns belong to the inline layout.

### Named kinds

An ungrouped named kind has prefix `10` and a 14-bit number `i` from 0 through `0x3FFF`. This gives 16,384 IDs, from `0x8000` through `0xBFFF`:

```text
id = 0x8000 | i
```

For a grouped kind, the prefix selects the block size and the group number `g` selects a block of that size. The member number `m` selects an ID within the block:

```text
32-ID block:  id = 0xC000 | (g << 5) | m
128-ID block: id = 0xE000 | (g << 7) | m
```

| Block size | Encodable `g` | Allocatable `g` | Member `m` |
| ---------- | ------------- | --------------- | ---------- |
| 32 IDs     | 0 to 255      | 0 to 255        | 0 to 31    |
| 128 IDs    | 0 to 63       | 0 to 62         | 0 to 127   |

All 256 blocks of 32 IDs in `0xC000..0xDFFF` are available for groups. Of the 64 blocks of 128 IDs in `0xE000..0xFFFF`, 63 are available for groups. The last block (`g = 63`) is reserved for [special values](#special-values).

Member zero is the plain kind. Its ID is the group base. Specialized kinds have nonzero member numbers, so a block has room for 31 or 127 specializations. Clear the member bits of any grouped kind ID to recover the group base.

### Special values

| Value    | Meaning                      |
| -------- | ---------------------------- |
| `0x0000` | End-of-input symbol          |
| `0xFFFE` | Internal error-repeat symbol |
| `0xFFFF` | Named `ERROR` kind           |

The parser uses the end-of-input and error-repeat symbols internally. Queries can match `ERROR` by an exact kind test.

The final 128-ID block, `0xFF80..0xFFFF`, contains the two error values. The other 126 IDs remain unused and cannot be assigned to kinds. Reserving the whole block excludes both error values from group tests.

## Matching

The compiler chooses an exact test or a group test when it resolves a kind constraint against the selected grammar. In both tests, `node_id` is the candidate node's kind ID.

- An exact test compares the entire `node_id` with the required `kind_id`.
- A group test uses the base ID of an allocated group, `group_base`. Its prefix selects the mask. Apply the mask to `node_id` and compare the result with `group_base`. Only named nodes can match.

| Test           | Comparison                         |
| -------------- | ---------------------------------- |
| Exact          | `node_id == kind_id`               |
| Group, 32 IDs  | `(node_id & 0xFFE0) == group_base` |
| Group, 128 IDs | `(node_id & 0xFF80) == group_base` |

Group 3 in the 32-ID encoding has base `0xC060`. The following tests use `kind_id = 0xC060` and `group_base = 0xC060`:

| `node_id` | Group | Member | Exact test | Group test |
| --------- | ----- | ------ | ---------- | ---------- |
| `0xC060`  | 3     | 0      | Yes        | Yes        |
| `0xC067`  | 3     | 7      | No         | Yes        |
| `0xC080`  | 4     | 0      | No         | No         |

Clearing the five member bits of `0xC067` gives `0xC060`. The group test matches this member even if the grammar never emits the plain kind.

A group test and an exact test for one of its members can match the same node. Try alternatives in source order. If a later test fails on the first path, the other alternative remains available for backtracking.

## Allocating anonymous indices

Allocate indices for all grammars together. Only names that require [indexed encoding](#indexed-encoding) take part. Keep every previous assignment, even for names that no current grammar declares.

### Inputs and validation

| Input               | Contents                                                             |
| ------------------- | -------------------------------------------------------------------- |
| Current names       | All distinct indexed names in the current grammar collection         |
| Previous names      | All indexed names allocated so far, including those no longer in use |
| Previous exceptions | Pairs of names and assigned indices that differ from their defaults  |

The previous names and exceptions are empty on the first allocation. Together they define the previous state. The exception map alone omits names that occupy their default indices.

Before assigning any new indices, check the inputs:

1. Check that every previous name requires indexed encoding.
2. Reject duplicate exception keys before converting the entries to a map, even if their values agree. Each exception must refer to a previous name and specify an integer from 0 through 16383 that differs from the name's default index.
3. Reconstruct each previous assignment using the exception index if present and the default index otherwise. If two names occupy the same index, reject the previous state. Do not move either name.
4. Reject the allocation if the union of current and previous names exceeds 16,384 distinct names. Count a name in both sets once. Previous names absent from the current grammars still count.

### Assigning indices

Mark each previously assigned index as occupied. A name with an exception occupies only its assigned index. Keep the exception even if the default index is free.

Process only **new names**: current names absent from the previous set. Assign all available defaults before resolving any collisions.

Both passes compare names in **byte order**. Compare unsigned UTF-8 bytes from left to right. The first unequal byte determines the order. If one name is a proper prefix of the other, the shorter name sorts first.

#### Pass 1: Assign free defaults

Visit indices from 0 through 16383. At each index, consider the new names with that default. Skip the index if there are none.

- If the index is free, assign it to the first name in byte order. Mark it occupied and add the other names to the waiting list.
- If the index is occupied, add all the names for that index to the waiting list.

#### Pass 2: Resolve collisions

After all default assignments are complete, sort the entire waiting list in byte order. Process each name in that order:

1. Start at the index immediately after the name's default. Scan upward, wrapping from 16383 to 0.
2. Assign the first free index encountered before the scan returns to the default.
3. Mark the index occupied and record the exception before processing the next name.

With valid inputs, the capacity check guarantees that each scan finds a free index.

### Validating the result

The result contains the union of current and previous names and the complete exception map. Check that:

- Each name has exactly one index from 0 through 16383.
- Distinct names have distinct indices.
- All previous assignments and exceptions remain unchanged.
- Each assignment agrees with the name's exception if present and its default otherwise.

If any input or result check fails, reject the entire allocation and emit no partial result. Retain the resulting name set and exception map for the next allocation only after all checks pass.

The same inputs produce the same assignments regardless of grammar order, declaration order or map iteration order. Different sequences of additions can produce different assignments for the same final name set.
