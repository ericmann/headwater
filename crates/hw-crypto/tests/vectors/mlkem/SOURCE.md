# ML-KEM-768 vectors

NIST ACVP-Server, https://github.com/usnistgov/ACVP-Server, directory
`gen-val/json-files/`, file `internalProjection.json` of:

- `ML-KEM-keyGen-FIPS203`: parameter set ML-KEM-768, tcId 26 and 27 (`keygen.txt`, fields d, z, ek, dk).
- `ML-KEM-encapDecap-FIPS203`: parameter set ML-KEM-768, function decapsulation, tcId 86 (valid) and 88 (modified ciphertext, implicit rejection) (`decap.txt`, fields dk, c, k).

Values are the ACVP hex strings lowercased, otherwise unmodified.
