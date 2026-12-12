# Kind IDs

- [Kinds and groups](#kinds-and-groups)
- [Encoding](#encoding)
  - [Anonymous kinds](#anonymous-kinds)
    - [Inline encoding](#inline-encoding)
    - [Assigning indices](#assigning-indices)
    - [Packing indices](#packing-indices)
  - [Named kinds](#named-kinds)
  - [Special values](#special-values)
- [Matching](#matching)

## Kinds and groups

Every node kind has a 16-bit ID. The same kind has the same ID across grammars. Grammars expose these IDs directly, and compiled queries use them to test nodes.

Named kinds describe constructs such as `id` and `str`. Anonymous kinds identify grammar-declared names such as `if` and `+`. An anonymous kind's ID comes from that name. A named `id` node whose source text is `if` still has the `id` kind.

A kind group contains named kinds that represent related forms of one construct. For example, the group `str` can contain `str/regular` and `str/raw`. Each member has its own kind ID. An exact test selects one kind, while a group test accepts any member of the group.

Each group contains kinds directly, and each kind belongs to at most one group. A named kind outside a group is an ungrouped kind.

A group occupies a block of 32 or 128 IDs.

The grammar defines each kind's fields and children. These can differ between members of a group and between grammars that use the same kind ID. A query is compiled for the selected grammar.

## Encoding

An ID is an unsigned 16-bit integer. Bit layouts below run from bit 15, the most significant bit, to bit 0. All numeric bounds are inclusive.

Anonymous IDs have bit 15 clear. They either contain the characters of a short name directly, called inline encoding, or contain an assigned index, called indexed encoding. Named IDs have bit 15 set.

| Bit layout          | Encoding            |
| ------------------- | ------------------- |
| `0aaaaaaa 0bbbbbbb` | Anonymous, inline   |
| `0hhhhhhh 1lllllll` | Anonymous, indexed  |
| `10iiiiiiiiiiiiii`  | Named, ungrouped    |
| `110ggggggggmmmmm`  | Named, 32-ID block  |
| `111ggggggmmmmmmm`  | Named, 128-ID block |

For anonymous IDs, bit 7 selects the inline or indexed encoding. For named IDs, the leading bits distinguish individual allocations from the two block sizes. The [special values](#special-values) have fixed meanings within these ranges.

The kind registry records which IDs identify kinds. Each grammar uses a subset of those kinds.

### Anonymous kinds

A name is the decoded string declared by a grammar, not its quoted or escaped spelling. Encode its exact Unicode scalar sequence as UTF-8. Keep all characters unchanged, including NUL and U+FEFF. Do not normalize, case-fold, trim, or add bytes such as a terminator, byte order mark, or length prefix. Malformed Unicode is an error rather than a reason to replace characters.

Names with identical UTF-8 bytes identify one anonymous kind, even when several grammars declare them. Whenever allocation sorts names, it compares unsigned UTF-8 bytes in order. The first unequal byte decides, and a proper prefix sorts first.

#### Inline encoding

The inline encoding stores one or two ASCII characters other than NUL, the character with code zero. For a two-character name, `a` contains the first character's code and `b` contains the second. For a one-character name, `a` is zero and `b` contains the character's code:

```text
id = (a << 8) | b
```

| Name | ID       |
| ---- | -------- |
| `+`  | `0x002B` |
| `->` | `0x2D3E` |
| `if` | `0x6966` |

A zero `a` distinguishes a one-character name from a two-character name. The character code in `b` is always nonzero. The inline encoding has 16,384 bit patterns, including unused patterns and the end-symbol value `0x0000`.

#### Assigning indices

All names that do not fit inline encoding use indexed encoding, including the empty string. The pool has 16,384 indices, from 0 through `0x3FFF`. Grammars share one allocation for the complete registry.

Each name has a default index: the first 14 bits of its SHA-256 digest, read as an unsigned integer. Here `d` contains the 32 digest bytes in standard order:

```text
d = SHA-256(UTF-8(name))
default_index = ((d[0] << 8) | d[1]) >> 2
```

An exception records a different index when the default cannot be used. It stores an index, not a packed ID.

Allocation uses three inputs:

- The deduplicated indexed names from the complete current grammar collection.
- All previously allocated indexed names.
- The retained exceptions for those previous names.

The previous-name set and exception map are empty for the first allocation. On later allocations, these two inputs define the authoritative previous state. A previous name uses its exception when present and its default otherwise.

Keep every previous assignment unchanged, including assignments for names that no current grammar declares. An exception occupies only its assigned index, not its default index. Keep the exception even if its default is free. The previous-name set is needed because names that use their defaults have no exception entry.

Before allocating, validate the previous state. Every previous name must require indexed encoding. Every exception must name one of those names and contain an integer index in range, different from its default. Duplicate exception keys are errors, even if their values agree. Reconstruct the previous assignments and reject any shared index. Such a collision is invalid state, not a reason to move a previous name.

The union of current and previous indexed names must contain at most 16,384 distinct names. Count a name present in both sets once. Retained names still count when absent from all current grammars.

Allocate only names not in the previous-name set:

1. Mark every previous assignment occupied.
2. Visit default indices from 0 through 16383. For new names sharing a default, assign it to the first name in byte order if the index is free. Leave all other names waiting. If the index is occupied, leave all of them waiting.
3. After all default assignments are complete, sort all waiting names together in byte order. For each name, start at the index after its default and scan upward, wrapping from 16383 to 0. Choose the first free index encountered before the scan returns to the default. Assign that index, mark it occupied, and record the exception before processing the next name.

With valid inputs within the capacity limit, each scan finds a free index. The result contains the union of current and previous names, every previous exception unchanged, and all newly recorded exceptions. Retain that name set and exception map for the next allocation.

Before accepting the result, check that each name has exactly one index in range, distinct names have distinct indices, all previous assignments and exceptions are unchanged, and each assignment agrees with its exception or default. Reject any failure as a whole. Do not emit a partial allocation.

For a first allocation containing these three names:

| Name          | Default | Assigned |
| ------------- | ------- | -------- |
| `anon_026255` | 6       | 6        |
| `anon_033204` | 7       | 7        |
| `anon_033903` | 6       | 8        |

`anon_026255` wins index 6 by byte order. Index 7 is reserved for `anon_033204` before the collision is resolved, so `anon_033903` takes 8. That last assignment is the only exception.

Next, add these three names in one allocation:

| Name          | Default | Assigned |
| ------------- | ------- | -------- |
| `anon_000377` | 6       | 10       |
| `anon_001085` | 9       | 9        |
| `anon_021447` | 8       | 11       |

`anon_000377` sorts before the existing owner of index 6, but the previous assignment stays fixed. Index 8 is occupied by the retained exception. The new default at 9 is reserved before the two waiting names are assigned, so they take 10 and 11 in byte order.

The same inputs produce the same allocation regardless of grammar order, declaration order, or map iteration order. Different sequences of additions can produce different assignments for the same final name set.

#### Packing indices

The indexed encoding splits an assigned index `i` into two seven-bit fields. The field `h` contains the high seven index bits, and `l` contains the low seven. Bit 7 separates these fields and is always set:

```text
id = ((i >> 7) << 8) | 0x0080 | (i & 0x7F)
i  = (((id >> 8) & 0x7F) << 7) | (id & 0x7F)
```

| Index | ID       |
| ----- | -------- |
| 0     | `0x0080` |
| 127   | `0x00FF` |
| 128   | `0x0180` |
| 16383 | `0x7FFF` |

The transition from index 127 to 128 skips the patterns used by inline encoding. Index zero encodes as `0x0080`, distinct from the end symbol. Each assigned index identifies the same anonymous name across grammars.

For example, `for` has UTF-8 bytes `66 6F 72`. Its SHA-256 digest begins `10 C2`, giving default index `0x0430`. Without an exception, that index packs as ID `0x08B0`.

Hashing and allocation take place during registry and grammar generation. Matching uses the emitted IDs directly.

### Named kinds

The `10` encoding allocates individual IDs to ungrouped named kinds. Its 14-bit number `i` ranges from 0 through `0x3FFF`:

```text
id = 0x8000 | i
```

This gives 16,384 IDs, from `0x8000` through `0xBFFF`.

The two grouped encodings contain a group number `g` and a member number `m`. The prefix and group number together select the block. The low member bits select an ID within it. Clearing those bits gives the group base, the first ID in the block. The prefix identifies the block size, so matching can derive the mask from the ID:

```text
32-ID block:  id = 0xC000 | (g << 5) | m
128-ID block: id = 0xE000 | (g << 7) | m
```

| Block size | `g` range | `m` range |
| ---------- | --------- | --------- |
| 32 IDs     | 0 to 255  | 0 to 31   |
| 128 IDs    | 0 to 63   | 0 to 127  |

The range `0xC000..0xDFFF` contains 256 blocks of 32 IDs. The range `0xE000..0xFFFF` contains 64 blocks of 128 IDs: 63 available for groups and one reserved for special values. These are encoding capacities, including member zero.

Member zero identifies the plain kind, such as `str` in the example above. Specialized kinds such as `str/regular` and `str/raw` have nonzero member numbers. The group base has all member bits clear, so it is also the plain kind's ID.

An exact test using the base selects only the plain kind. A group test using the same base selects any member. The compiler chooses the test when it resolves the query against the selected grammar.

### Special values

| Value    | Meaning                      |
| -------- | ---------------------------- |
| `0x0000` | End-of-input symbol          |
| `0xFFFE` | Internal error-repeat symbol |
| `0xFFFF` | Named `ERROR` kind           |

The parser uses the end-of-input and error-repeat symbols internally. Queries can match `ERROR` by an exact kind test.

The final 128-ID block, `0xFF80..0xFFFF`, has group number 63. Its last two IDs are the fixed error values listed above. The other 126 IDs remain unused and cannot be assigned to kinds. The whole block is excluded from group allocation, which keeps both error values outside group tests.

## Matching

When the compiler resolves a kind constraint against the selected grammar, it chooses an exact test or a group test. An exact test compares the complete kind ID. A group test accepts a named node when clearing its member bits gives the required group base.

In the comparisons below, `node_id` is the candidate node's kind ID. `kind_id` selects one kind, and `group_base` selects an allocated group.

| Test           | Comparison                         |
| -------------- | ---------------------------------- |
| Exact          | `node_id == kind_id`               |
| Group, 32 IDs  | `(node_id & 0xFFE0) == group_base` |
| Group, 128 IDs | `(node_id & 0xFF80) == group_base` |

The prefix of `group_base` selects the mask. A group test can match specialized members even when the grammar emits no nodes of the plain kind.

For example, group number 3 in the 32-ID encoding has base `0xC060`. An exact test and a group test using that value give different results:

| Node ID  | Exact | Group |
| -------- | ----- | ----- |
| `0xC060` | Yes   | Yes   |
| `0xC067` | No    | Yes   |
| `0xC080` | No    | No    |

`0xC067` is member 7 of group 3. Clearing its five member bits gives `0xC060`. By contrast, `0xC080` is member zero of group 4. The exact test accepts only the plain kind at `0xC060`, while the group test also accepts its specializations.

A group test and an exact test for one of its members can accept the same node. Query alternatives retain their source-order preference. If later tests fail in the first alternative, the other alternative remains available for backtracking.
