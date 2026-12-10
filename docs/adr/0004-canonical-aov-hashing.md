# ADR 0004: Fingerprinting render passes with BLAKE3, plus per-tile fingerprints

**Status:** accepted, 9 December 2026

## Decision

A render pass's fingerprint covers a domain tag, the hashing policy, the
image dimensions and the pixel values, laid out in one canonical way:
row-major, starting at the top left, channels interleaved, each value a
little-endian `f32`. The default policy treats all NaNs as one and `-0.0`
as `+0.0`. Alongside each whole-image fingerprint we store a fingerprint for
every tile, 32 pixels square by default, so that a difference can be located
without reading any pixels back.

## Why not fingerprint the file?

Two files can hold identical images and still differ byte for byte, because
of EXR compression, the order of attributes or a timestamp. And a hash of a
whole file can never say *where* two images differ. Hashing the decoded
pixels makes the fingerprint a property of the image itself.

## Why BLAKE3?

It is fast (several gigabytes a second, using SIMD), produces 256-bit
digests, has a well-reviewed pure-Rust implementation, and is widely
trusted.
