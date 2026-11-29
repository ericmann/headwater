// SPDX-License-Identifier: Apache-2.0

//! The only source of randomness in this crate: a counter-mode stream of hashes of the
//! seed, so a failing run replays exactly.

use hw_crypto::hash::h;

/// Domain-separation tag of the stream.
const TAG: &str = "hw-sim/rng/v1";
/// Parts per million in a whole.
const PPM_SCALE: u64 = 1_000_000;

/// One independent random stream of a seed. Streams with different numbers do not
/// share values.
#[derive(Clone, Debug)]
pub struct SimRng {
    seed: u64,
    stream: u64,
    counter: u64,
}

impl SimRng {
    pub fn new(seed: u64, stream: u64) -> SimRng {
        SimRng {
            seed,
            stream,
            counter: 0,
        }
    }

    /// The first eight bytes of `H(TAG, seed || stream || counter)`, big-endian.
    pub fn next_u64(&mut self) -> u64 {
        let mut input = Vec::with_capacity(24);
        input.extend_from_slice(&self.seed.to_be_bytes());
        input.extend_from_slice(&self.stream.to_be_bytes());
        input.extend_from_slice(&self.counter.to_be_bytes());
        self.counter += 1;
        let digest = h(TAG, &input);
        let mut first = [0u8; 8];
        first.copy_from_slice(&digest[..8]);
        u64::from_be_bytes(first)
    }

    /// Fill `buf` from successive `next_u64` values.
    pub fn fill(&mut self, buf: &mut [u8]) {
        for chunk in buf.chunks_mut(8) {
            let bytes = self.next_u64().to_be_bytes();
            chunk.copy_from_slice(&bytes[..chunk.len()]);
        }
    }

    /// A value in `0..n`. `n` must be above zero; zero gives zero.
    pub fn below(&mut self, n: u64) -> u64 {
        if n == 0 {
            return 0;
        }
        ((u128::from(self.next_u64()) * u128::from(n)) >> 64) as u64
    }

    /// True with probability `ppm` parts per million: never at zero, always at a
    /// million or more.
    pub fn chance_ppm(&mut self, ppm: u32) -> bool {
        let ppm = u64::from(ppm);
        if ppm == 0 {
            return false;
        }
        if ppm >= PPM_SCALE {
            return true;
        }
        self.below(PPM_SCALE) < ppm
    }
}
