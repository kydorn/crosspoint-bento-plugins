//! FNV-1a 64-bit hashes used for stable path identities, cache filenames,
//! catalogue tree hashes and reading-log fingerprints. Pure arithmetic; the
//! streaming update lets callers hash concatenated pieces without a buffer.

/// FNV-1a 64-bit offset basis.
const OFFSET: u64 = 0xCBF2_9CE4_8422_2325;
/// FNV-1a 64-bit prime.
const PRIME: u64 = 0x0000_0100_0000_01B3;

/// Hashes `bytes` in one shot.
#[inline(never)]
pub fn fnv1a(bytes: &[u8]) -> u64 {
    fnv1a_update(OFFSET, bytes)
}

/// Continues an FNV-1a 64-bit hash over `bytes` (streaming equivalent of
/// hashing the concatenation with [`fnv1a`]).
pub fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(PRIME);
    }
    hash
}

/// Maps the 0 hash sentinel to 1 for stable non-zero identities.
#[inline]
pub fn nonempty_hash(hash: u64) -> u64 {
    if hash == 0 { 1 } else { hash }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fnv1a_known_values_and_streaming_updates() {
        assert_eq!(fnv1a(b""), OFFSET);
        assert_eq!(fnv1a(b"hello"), 0xa430_d846_80aa_bd0b);
        let data = b"folders/folder\0manifest-id\0version\0icon.png";
        let whole = fnv1a(data);
        for split in 0..=data.len() {
            let (head, tail) = data.split_at(split);
            assert_eq!(fnv1a_update(fnv1a(head), tail), whole, "split {split}");
        }
        let mut streamed = OFFSET;
        for chunk in data.chunks(3) {
            streamed = fnv1a_update(streamed, chunk);
        }
        assert_eq!(streamed, whole);
        assert_eq!(fnv1a_update(OFFSET, &[]), OFFSET);
        assert_eq!(nonempty_hash(0), 1);
        assert_eq!(nonempty_hash(1), 1);
        assert_eq!(nonempty_hash(whole), whole);
    }
}
