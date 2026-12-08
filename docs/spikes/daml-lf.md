# Spike: reading Daml-LF packages in Rust

Question (SPEC 6.11): can Daml the format be taken as an upstream dependency, reading compiled packages in Rust, with no JVM, no Nix and no Canton at build or run time? The code is under `spikes/daml-lf/`, outside the Cargo workspace, and nothing in the product depends on it. A statement here was verified by running something unless it is marked unverified.

## Compiling the four templates

| Item | Value |
|---|---|
| Compiler | `damlc` from the upstream Daml SDK release 3.4.11 (tag `v3.4.11`, commit `de513339189206e5bcae77b2cfc68afda9b05ef5`) |
| Release tarball, linux-aarch64 | SHA-256 `3bd09d97003aa266b85d72fa1825dc3ea0fa814be8755a2d3c3356987909cc30` (the one used) |
| Release tarball, linux-x86_64 | SHA-256 `607562a3aca62501bb2595a628e548651672186087384f60cb9fae999ba1c62d` (pinned from the release's asset digests; not run) |
| Container image | `debian:bookworm-slim@sha256:e67eeead736ff7bbe258ef088bff683635c561b1fcfefad0806c1df4ab49ce0e` |
| DAR | `spikes/daml-lf/dar/ledger-templates-0.1.0.dar`, 417086 bytes |
| DAR SHA-256 | `8fb1974efa7efc8efdf567ab74e0a4f83dff7cb929ddb71503d0f57d1d67e1ec` |

**The compiler ran without a JVM.** The container has no `java`, only the `damlc/` directory of the release is extracted, and the build runs with `--network none`. The assumption of SPEC 6.11 holds for compiling. The release tarball also carries `canton.jar` and `daml-sdk.jar`; neither is extracted. No Nix and no Canton were used.

Two builds on the same machine produced the same DAR bytes. Whether the x86_64 compiler produces the same bytes is unverified.

`spikes/daml-lf/build-dar.sh` repeats the build, and `spikes/daml-lf/dar/build-transcript.txt` is the output of the committed one, including the compiler's own listing of the archive. The DAR holds 30 packages (the template package and 29 from `daml-prim`, `daml-stdlib` and their small split-out packages), the sources, and the compiler's interface files.

The release tarball is 772 MB for aarch64. It is fetched once from the upstream release page and is not committed.

### How the Daml mirrors the native templates

The sources are `spikes/daml-lf/daml/Iou.daml`, `Treasury.daml` (which holds `Treasury` and `Proposal`) and `Swap.daml`. Signatories, observers, controllers, consuming flags and body checks follow `crates/hw-contracts/`. Where the language forced or invited a difference:

- `Treasury` and `Proposal` refer to each other, so they share a module.
- The native enum `Action` is `ProposedAction`: the Prelude already exports `Action`, and a single-constructor record must share its type's name, so the variant carries a record, `IouTerms`.
- `Renew` takes `newExpiresAt`, because `expiresAt` is a field of the template.
- `Propose` by a non-member yields an empty controller list in both. That a Daml ledger rejects an empty controller list as an authorization failure is unverified.
- Amounts and thresholds are `Int` (signed 64-bit); the native types are `u64` and `u32`. Times are `Time` (microseconds); the native ones are `u64` milliseconds of record time.
- The bodies read time with `getTime`, which is ledger time. The native bodies read the record time the ordering service attests.
- The native templates declare `amount` (used by delegation limits) and `reassigners`. A Daml template has no slot for either.
- `Swap.Settle` fetches both `Iou`s; the type `ContractId Iou` stands in for the native check that the fetched template is `Iou`.

No Daml script or ledger ran these templates. That they compile is verified; that they behave as the native ones do is unverified.

## Reading the DAR in Rust

**It can be read with no JVM, no Nix, no Canton and no `protoc`.** `spikes/daml-lf/reader/` is a Cargo project of its own. It generates Rust from the upstream definitions at build time with `protox` 0.10.0 and `prost` 0.14.6, opens the DAR with `zip` 9.9.0, and decodes all 30 archives. `spikes/daml-lf/reader-output.txt` is its output, unedited, and `spikes/daml-lf/comparison.md` sets that against the native templates.

```
cargo build --manifest-path spikes/daml-lf/reader/Cargo.toml
spikes/daml-lf/reader/target/debug/daml-lf-reader spikes/daml-lf/dar/ledger-templates-0.1.0.dar
```

Vendored, at upstream commit `de513339189206e5bcae77b2cfc68afda9b05ef5` (tag `v3.4.11`), under `spikes/daml-lf/reader/proto/`:

| File | SHA-256 |
|---|---|
| `com/digitalasset/daml/lf/archive/daml_lf.proto` | `c0ee12dee206d8e72e9f61a5b50b4b839f149f701ccd205403f9f5bed7c5b346` |
| `com/digitalasset/daml/lf/archive/daml_lf2.proto` | `84d541a7bae38365461e121b9cb57274a96456dabc8d85a4832a4f1dba196b31` |
| `LICENSE` (Apache-2.0) | `7b126f2ec85d5645b61f26d2d9ba89231b96de708ab396549533c6d4064752ad` |

### What was read

The template package is Daml-LF 2.2. The DAR mixes versions: 3 packages are 2.2 and 27 are 2.1, so a reader of one compiled package already has to accept two.

Each archive names itself by the SHA-256 of its payload bytes. The reader does not recompute it; a separate one-off script did, and all 30 matched.

Things a reader has to handle that the definitions do not make plain:

- The 2.2 output stores expressions in a per-package table (`interned_expr`) and builds applied types from `tapp`. The comments in `daml_lf2.proto` mark both as available in `2.dev` only. A reader written from the comments fails on the first template; this one did.
- The definitions nest past the default recursion limit of `prost`; the reader switches the limit off. A ledger accepting packages from others would need its own bound.
- Almost nothing of a template is where the template is. `signatories` is a call to a generated value, a choice body is another, and `create`, `exercise` and `fetch` sit inside generated wrappers. Reading a template means following references.
- `getTime` is reached through a standard-library value, not written in the template package.
- The compiler adds an `Archive` choice to every template.

### Forms used

Counts of the forms `daml_lf2.proto` defines, leaving out the ones numbered 1000 and up (development only) and `interned_expr` (storage, not language). "Reached" follows every value reference from the four templates' preconditions, signatories, observers, controllers and bodies. It is an upper bound on what evaluation touches, because a referenced type-class dictionary brings all its methods.

| Kind | Defined | Reached by the four templates | In all standard-package values |
|---|---|---|---|
| Expression forms | 41 | 24 | 26 |
| Update forms | 15 | 6 (`block`, `create`, `exercise`, `fetch`, `get_time`, `pure`) | 5 (`block`, `get_time`, `ledger_time_lt`, `pure`, `try_catch`) |
| Case patterns | 8 | 8 | 8 |
| Builtin functions | 66 | 16 | 66 |
| Literal kinds | 6 | 2 | 4 |

The four templates reach 309 value definitions in 4 packages. The standard packages in the DAR define 2877 values and 4 exceptions, and no interface.
