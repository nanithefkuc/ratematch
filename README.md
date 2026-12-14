> [!WARNING]
> This library was made with the help of AI. Audit the code yourself, or with
> your own agent before using.

# ratematch — Coordinate Maps, Interleavers & Rate-Matching Schedules

Finite coordinate maps $\pi : [M] \to [N]$ with eager stable inverse CSR
fibres, zero-allocation scalar and fixed-stride row transfers, independent
mother-domain `Shortening` annotations with validated `BoundSchedule<'a>`
bindings, and deterministic mathematical interleavers.

`ratematch` owns the coordinate-index correspondence between a mother code block
$[N]$ and a transmitted block $[M]$ (puncturing, repetition, circular buffer
selection, and interleaving). Codecs and decoding engines compose these schedules
and inverse fibres for forward symbol/bit gather and canonical ordered reverse
accumulation without duplicating index validation or shortening checks.

The crate root carries `#![forbid(unsafe_code)]`, builds under `#![no_std]`
with `alloc`, and has zero runtime dependencies (`default = []`).

## Installation

The minimum supported Rust version is `1.93` (edition `2024`).

```toml
[dependencies]
ratematch = "=0.1.0"
```

## Modules

| Module | Contents |
| --- | --- |
| `ratematch` | `RateMatchError` |
| `ratematch::schedule` | `Schedule`, `Shortening`, `BoundSchedule<'a>`, `Coordinate` |
| `ratematch::interleave` | `Padding`, `rectangular`, `permuted_columns`, `subblocks`, `triangular`, `bit_reversal`, `qpp` |

## Benchmarks

See [`BENCHMARKS.md`](BENCHMARKS.md) for benchmark surfaces and measurement
methodology.

## License

MIT.
