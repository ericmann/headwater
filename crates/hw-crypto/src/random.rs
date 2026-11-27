// SPDX-License-Identifier: Apache-2.0

//! The only OS randomness in the library.

/// Fill `buf` from the operating system. Panics only if the OS has no entropy source,
/// which no caller can recover from.
pub fn os_random(buf: &mut [u8]) {
    getrandom::fill(buf).expect("operating system randomness unavailable");
}
