# Spike: reading Daml-LF packages in Rust

Question (SPEC 6.11): can Daml the format be taken as an upstream dependency, reading compiled packages in Rust, with no JVM, no Nix and no Canton at build or run time? The code is under `spikes/daml-lf/`, outside the Cargo workspace, and nothing in the product depends on it.

## How statements are marked

| Mark | Meaning |
|---|---|
| [compiler] | verified by running the upstream compiler |
| [reader] | verified by running the reader in `spikes/daml-lf/reader/` |
| [unverified] | not verified by either. Where the statement comes from reading or comparing upstream files, it says which |

A mark at the head of a section or table covers all of it, except where a line carries its own.

## Answer

Yes for reading. [compiler] [reader] A package written in Daml compiled without a JVM, and a Rust program decoded the compiled package and every package it depends on, with no JVM, Nix, Canton or `protoc`.

Running a package is a different matter and was not tried. [unverified] It needs an interpreter and several protocol decisions, listed below.

## Compiling the four templates

[compiler]

| Item | Value |
|---|---|
| Compiler | `damlc` from the upstream Daml SDK release 3.4.11 (tag `v3.4.11`, commit `de513339189206e5bcae77b2cfc68afda9b05ef5`) |
| Release tarball, linux-aarch64 | SHA-256 `3bd09d97003aa266b85d72fa1825dc3ea0fa814be8755a2d3c3356987909cc30`, 772 MB (the one used) |
| Release tarball, linux-x86_64 | SHA-256 `607562a3aca62501bb2595a628e548651672186087384f60cb9fae999ba1c62d` [unverified: taken from the release's asset digests, never run] |
| Container image | `debian:bookworm-slim@sha256:e67eeead736ff7bbe258ef088bff683635c561b1fcfefad0806c1df4ab49ce0e` |
| DAR | `spikes/daml-lf/dar/ledger-templates-0.1.0.dar`, 417086 bytes |
| DAR SHA-256 | `8fb1974efa7efc8efdf567ab74e0a4f83dff7cb929ddb71503d0f57d1d67e1ec` |

**The compiler ran without a JVM.** The container has no `java`, only the `damlc/` directory of the release is extracted, and the build runs with `--network none`. The assumption of SPEC 6.11 holds for compiling. The release tarball also carries `canton.jar` and `daml-sdk.jar`; neither is extracted.

Two builds on the same machine produced the same DAR bytes. [unverified] Whether the x86_64 compiler produces the same bytes is not known.

`spikes/daml-lf/build-dar.sh` repeats the build, and `spikes/daml-lf/dar/build-transcript.txt` is the output of the committed one, including the compiler's own listing of the archive. The DAR holds 30 packages (the template package and 29 from `daml-prim`, `daml-stdlib` and their split-out packages), the sources, and the compiler's interface files. The tarball is fetched from the upstream release page and is not committed.

### How the Daml mirrors the native templates

The sources are `spikes/daml-lf/daml/Iou.daml`, `Treasury.daml` (which holds `Treasury` and `Proposal`) and `Swap.daml`. [reader] Signatories, observers, controllers, consuming flags and body checks match `crates/hw-contracts/`; `spikes/daml-lf/comparison.md` has the table. Where the language forced or invited a difference:

- `Treasury` and `Proposal` refer to each other, so they share a module.
- The native enum `Action` is `ProposedAction`: the Prelude already exports `Action`, and a single-constructor record must share its type's name, so the variant carries a record, `IouTerms`. [compiler]
- `Renew` takes `newExpiresAt`, because `expiresAt` is a field of the template.
- `Propose` by a non-member yields an empty controller list in both. [unverified] That a Daml ledger rejects an empty controller list as an authorization failure.
- Amounts and thresholds are `Int` (signed 64-bit); the native types are `u64` and `u32`. Times are `Time` (microseconds); the native ones are `u64` milliseconds.
- The bodies read time with `getTime`, which is ledger time. The native bodies read the record time the ordering service attests.
- `Swap.Settle` fetches both `Iou`s; the type `ContractId Iou` stands in for the native check that the fetched template is `Iou`.

[unverified] No Daml script or ledger ran these templates, so that they behave as the native ones do is not shown.

## Reading the DAR in Rust

`spikes/daml-lf/reader/` is a Cargo project of its own. It generates Rust from the upstream definitions at build time with `protox` 0.10.0 and `prost` 0.14.6, opens the DAR with `zip` 9.9.0, and decodes all 30 archives. [reader] `spikes/daml-lf/reader-output.txt` is its output, unedited.

```
cargo build --manifest-path spikes/daml-lf/reader/Cargo.toml
spikes/daml-lf/reader/target/debug/daml-lf-reader spikes/daml-lf/dar/ledger-templates-0.1.0.dar
```

[unverified] Each archive names itself by the SHA-256 of its payload bytes. The reader does not recompute it; a one-off script did when the reader was written, and all 30 matched. A ledger would have to check it.

## Version read and stability of the encoding

[reader] The template package is Daml-LF 2.2, the compiler's output when no target is given. The DAR mixes versions: 3 packages are 2.2 and 27 are 2.1.

[compiler] [reader] The same sources built with `--target=2.1` give 30 packages all at 2.1, which the same reader reads with the same templates and the same form counts. The visible difference is that 2.2 splits an application to two arguments into two applications.

Things a reader has to handle:

- [reader] The 2.2 output stores expressions in a per-package table (`interned_expr`) and builds applied types from `tapp`. The comments in `daml_lf2.proto` mark both as available in `2.dev` only, and the first version of this reader failed on the first template for believing them. [unverified] Upstream's `LanguageVersion.scala` at `v3.4.11` puts expression interning at 2.2.
- [reader] The definitions nest past the default recursion limit of `prost`, so the reader switches the limit off. A ledger accepting packages from others would need its own bound.
- [reader] Almost nothing of a template is written in the template record. `signatories` is a call to a generated value, a choice body is another, and `create`, `exercise` and `fetch` sit inside generated wrappers. Reading a template means following references.

Across upstream releases, all of the following is [unverified] by the compiler or the reader. It comes from comparing `daml_lf2.proto` field by field between tags of the upstream repository, and from its release list.

| From | To | Fields added | Removed | Changed |
|---|---|---|---|---|
| `v3.2.0-snapshot.20240821.0` | `v3.3.0-snapshot.20250930.0` | 0 | 0 | 0 |
| `v3.3.0-snapshot.20250930.0` | `v3.4.0-rc2` | 41 | 48 | 37 |
| `v3.4.0-rc2` | `v3.4.11` | 1 | 0 | 0 |

- Most of the large step is renaming of message types that keeps field numbers, development features moving to stable numbers (the `TEXTMAP` builtins went from 1001 and up to 60 and up), and removal of scenarios and other development forms. Whether a 2.1 package from an older compiler decodes with the newer definitions was not tried.
- Within the 3.4 line the definitions barely moved (`daml_lf.proto` is byte-identical from `v3.4.0-rc2` to `v3.4.11`). The step into that line was large.
- The 2.10 line, still released (`v2.10.6`, August 2026), keeps Daml-LF 1 stable definitions (1.14, 1.15, 1.17). This reader refuses anything but Daml-LF 2.
- The tree at `v3.5.0-snapshot.20260403.0` holds no `daml_lf*.proto`, and that release publishes no `protobufs` archive containing one. Where 3.5 keeps the definitions was not established. A later flight that vendors them should settle this first.

The practical reading: pin one compiler release, one target version and one copy of the definitions, and treat any change of them as a migration with its own tests.

## Forms the four templates use

[reader] Counts of the forms `daml_lf2.proto` defines, leaving out those numbered 1000 and up (development only) and `interned_expr` (storage, not language). "Reached" follows every value reference from the four templates' preconditions, signatories, observers, controllers and bodies. It is an upper bound on what evaluation touches, because a referenced type-class dictionary brings all of its methods.

| Kind | Defined | Reached by the four templates | In all standard-package values |
|---|---|---|---|
| Expression forms | 41 | 24 | 26 |
| Update forms | 15 | 6 (`block`, `create`, `exercise`, `fetch`, `get_time`, `pure`) | 5 (`block`, `get_time`, `ledger_time_lt`, `pure`, `try_catch`) |
| Case patterns | 8 | 8 | 8 |
| Builtin functions | 66 | 16 | 66 |
| Literal kinds | 6 | 2 | 4 |

The expression forms reached: `abs`, `app`, `builtin`, `builtin_con`, `builtin_lit`, `case`, `cons`, `enum_con`, `from_any_exception`, `let`, `nil`, `rec_con`, `rec_proj`, `rec_upd`, `struct_con`, `struct_proj`, `throw`, `to_any_exception`, `ty_abs`, `ty_app`, `update`, `val`, `var_interned_str`, `variant_con`. The builtins reached are in the reader output.

The four templates reach 309 value definitions in 4 packages. The standard packages in the DAR define 2877 values and 4 exceptions, and no interface.

## Size of an interpreter

The counts are [reader]; reading them as an estimate of work is [unverified].

| Target | Expression | Update | Pattern | Builtin | Literal | Forms to implement |
|---|---|---|---|---|---|---|
| These four templates | 24 | 6 | 8 | 16 | 2 | 56 |
| These and the standard library (union) | 26 | 8 | 8 | 66 | 4 | 112 |
| Everything stable the format defines | 41 | 15 | 8 | 66 | 6 | 136 |

- Some of the 56 are trivial once types are erased (`ty_abs`, `ty_app`).
- Some of the 16 builtins are there only because a failed `ensure` renders the contract as text for its message. They cannot be left out without leaving that path undefined.
- The 66 builtins of the standard library include decimal arithmetic and hash and signature checks. The hash and signature ones would belong in `hw-crypto`.
- Not counted, and needed all the same: name and package resolution, archive hash checking, a type check or some other validation of packages from others, a bound on evaluation steps and depth, and a canonical encoding of values.

## What the ledger would have to add

| Daml assumes | What these templates use | What the ledger has, and what is missing |
|---|---|---|
| Contract keys | none [reader] | Nothing to add. [unverified] Upstream's `LanguageVersion.scala` puts keys in `2.dev` only, so stable packages cannot use them |
| `fetch` | `Swap.Settle`, twice [reader] | `Ctx::fetch` exists and returns nothing for an inactive contract. [unverified] A Daml ledger also requires a stakeholder of the fetched contract among the authorizers, and aborts on failure; both would be new |
| Time | `get_time` in `Execute`, `Expire`, `Renew`, `Settle` [reader] | Record time is already an argument. Missing: microseconds, and `ledger_time_lt` for library helpers. [unverified] Daml's ledger time may differ from record time by a bounded skew; the protocol would have to say they are the same here |
| Exceptions | `throw`, `to_any_exception`, `from_any_exception` reached through `assertMsg` and `ensure` [reader] | An abort maps to `E_CHOICE_FAILED`, or `E_BAD_ARGS` for a precondition. Catching (`try_catch`, standard library only) needs rollback of part of a transaction, which the interpreter's single overlay does not do |
| Interfaces | none: no template implements one and the DAR defines none [reader] | Nothing for these four. Supporting them adds the interface expression and update forms |
| Typed values | records, variants, lists, `Int`, `Text`, `Time`, `Party`, `ContractId` [reader] | Contract arguments are canonical bytes decoded by Rust structs. A protocol rule would have to define the canonical encoding of a Daml value, since one encoder covers hashed and signed bytes |
| Party identity | `Party` [reader] | Parties here are 32-byte ids. [unverified] A Daml party is a string; the mapping must be fixed in the protocol |
| Template identity | package id plus qualified name [reader] | Commands name a template by a bare string. A command would have to carry the package id |

## Mapping authorization and reassigners

[unverified] The Daml side of this section is from knowledge of its ledger model; no Daml ledger was run. The compiled facts are [reader].

| Rule | Here (`hw-contracts` interpreter) | Daml |
|---|---|---|
| Create | every signatory is in the authority set | the same |
| Exercise | controllers non-empty and in the authority set | the same |
| Authority inside a body | the contract's signatories and the controllers | the same. Replacing that set is a `2.dev` feature (`authorizers`) |
| Fetch | authorizes nothing and is not checked | needs a stakeholder among the authorizers |
| Observers | contract observers; every node of a domain sees everything | also choice observers, which matter for privacy this ledger does not have. All four templates have none [reader] |
| `Archive` | no such choice | added by the compiler to all four templates, consuming, controlled by the signatories [reader]. A ledger must allow it or refuse it by name |

`reassigners` has no counterpart: [reader] the compiled templates carry signatories, observers, a precondition, choices, an optional key and interface instances, and nothing else. The declared `amount` that delegation limits read is the same case. Three ways to supply them:

1. A declaration beside the package, keyed by package id and template, naming the fields: for `Iou`, reassigners `owner` and amount `amount`. Smallest, and checkable when the package is admitted.
2. A Daml interface (`Reassignable`) with a view that returns the parties. It stays inside the language and makes the interpreter implement interfaces.
3. A rule that the signatories may reassign. It changes the behaviour of `Iou`, whose reassigner is its owner and whose signatory is its issuer.

## Licences

| Vendored | Licence |
|---|---|
| `reader/proto/com/digitalasset/daml/lf/archive/daml_lf.proto`, SHA-256 `c0ee12dee206d8e72e9f61a5b50b4b839f149f701ccd205403f9f5bed7c5b346` | Apache-2.0, by its SPDX header; copyright Digital Asset |
| `reader/proto/com/digitalasset/daml/lf/archive/daml_lf2.proto`, SHA-256 `84d541a7bae38365461e121b9cb57274a96456dabc8d85a4832a4f1dba196b31` | the same |
| `reader/proto/LICENSE`, SHA-256 `7b126f2ec85d5645b61f26d2d9ba89231b96de708ab396549533c6d4064752ad` | the upstream repository's licence file, Apache-2.0 |
| `dar/ledger-templates-0.1.0.dar`, which contains compiled `daml-prim` and `daml-stdlib` | [unverified] Apache-2.0 as part of the upstream release. Whether any of it, notably the `GHC.*` modules, carries further notices was not checked |

The definitions are from upstream commit `de513339189206e5bcae77b2cfc68afda9b05ef5` (tag `v3.4.11`) and are unmodified. The project's `NOTICE` was not edited; if any of this moves into the product, attribution has to be decided then.

[unverified] The reader's 73 Rust dependencies are not vendored. Their declared licences, from `cargo metadata`, are all permissive or offer a permissive choice (MIT, Apache-2.0, Zlib, Unlicense, CC0, Unicode-3.0).

## Recommendation

[unverified] Take the format; do not take the platform. Reading is cheap and has no heavy dependency. The cost is in the interpreter and, more, in the protocol rules that must exist before an interpreter's result can be signed over.

A proposed scope for a later flight, in order:

1. Protocol first, by the owner: the canonical encoding of Daml values, template identity by package id, how a party maps, `fetch` authorization, the `Archive` choice, ledger time as record time, and where `reassigners` and `amount` are declared (option 1 above).
2. Pin compiler 3.4.11 with `--target=2.1`, which avoids the 2.2 table encoding, and the matching definitions. Settle where later releases publish them.
3. A pure interpreter crate for the 56 forms, behind the existing `Template` and `Choice` traits, with a step and depth bound, no panic on any input, and anything else refused when the package is admitted.
4. Differential tests: the compiled templates and the native ones fed the same commands must give the same effects and the same rejections, in the existing scenarios and in the simulation. The native templates stay until they do.
5. Left out: interfaces, contract keys, `try_catch`, decimals and the hash and signature builtins.

If step 1 is not wanted, the useful stopping point is what this spike already has: Daml as a notation for stating templates, checked against the native ones by reading.
