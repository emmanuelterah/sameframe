# ADR 0004 — Canonical AOV hashing with BLAKE3, plus tile digests

**Status:** accepted · 2026-12-09

## Decision
A digest covers a domain tag, the hash policy, the dimensions and the samples
in one canonical layout (row-major, top-left origin, interleaved, `f32` LE).
Default policy folds NaN payloads and signed zero. Per-tile digests (default
32 px) are stored alongside so localisation needs no pixels.

## Why not hash the file?
Two byte-identical images can be different files (EXR compression, attribute
order, timestamps), and two different images can't be localised from a file
hash. Hashing *decoded pixels* makes the digest a property of the image.

## Why BLAKE3?
Fast (multi-GB/s, SIMD), 256-bit, pure-Rust crate, well-reviewed.
