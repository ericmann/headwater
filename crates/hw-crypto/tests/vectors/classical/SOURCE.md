# Classical lane vectors

- `p256_rfc6979.txt`: RFC 6979 appendix A.2.5 (P-256, SHA-256), messages `sample` and `test`.
  The RFC's `s` may be high; tests compare after low-S normalisation (`s' = min(s, n - s)`).
- `ed25519_rfc8032.txt`: RFC 8032 section 7.1, tests 1 and 2. Test 1 has an empty message (`msg =`).
