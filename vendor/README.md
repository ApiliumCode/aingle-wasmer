# Wasmer 6 host patches

The default Cranelift backend provides native instruction metering on Windows
and Linux. The conductor in AIngle has a separate Wasmer 7 adapter. Its Windows
V8 backend lacks this middleware, and its adapter omits the public `WasmEngine`,
`WasmInstance` and `prelude` APIs. Keep these APIs until consumers can migrate
to a common runtime with equivalent Windows metering and guest ABI tests.

## Build and distribution

Run from the root with a stable Rust toolchain and cargo-audit installed.

```sh
cargo test --locked --workspace
cargo test --locked -p wasmer-derive --lib
cargo audit --deny warnings
cargo package --locked --no-verify --workspace --exclude aingle_wasmer_host
```

Cargo reads `[patch.crates-io]` only from the workspace root. Packaging the host
without those patches resolved `ruzstd 0.5.0`, `memmap2 0.6.2`, `paste 1.0.15`
and `proc-macro-error2 2.0.1` again. Only the host is excluded from publication.
Downstream Git and path users must copy all five patch entries to their own
workspace root, adjust paths to this checkout and audit their own lockfile.
The guest, common, codec and bytes packages do not require these patches.

`WasmEngine` compiles direct and cached modules with a fresh meter per module.
Use a private cache directory only. Persistent cache files contain executable
native code. The metered cache uses a new directory per platform, compiler and
engine configuration so old unmetered artifacts are never loaded. MessagePack
records and guest wire formats are unchanged. Standalone `ModuleCache::new`
uses Wasmer's default engine without a configured instruction budget.

## Sources and local changes

The Wasmer crates below come from [Wasmer 6.1.0](https://github.com/wasmerio/wasmer/tree/3189527eec99cfea7e6991328509e72ed0bec2e0/lib).
The published archives were verified against the SHA-256 values in the
pre-patch lockfile. Local copies retain upstream sources, licenses, build
inputs and normalized manifests. Packaging metadata, crate-local lockfiles
and external integration suites are excluded. Local packages disable publication.

| Directory | Source and changes |
| --- | --- |
| [wasmer](wasmer/LICENSE) | MIT. Use `pastey` for the same identifier generation. |
| [wasmer-compiler](wasmer-compiler/LICENSE) | MIT. Require `memmap2 >=0.9.12` within the 0.9 series. |
| [wasmer-derive](wasmer-derive/LICENSE) | MIT. Return `syn::Error` diagnostics, retaining layout checks and generated padding logic. |
| [shared-buffer](shared-buffer/LICENSE_MIT.md) | [0.1.4](https://github.com/wasmerio/shared-buffer/tree/65e72d29726a748b71f754846fef3dad7df64f61), MIT or [Apache-2.0](shared-buffer/LICENSE_APACHE.md). Same `memmap2` update. |
| [object](object/Cargo.toml) | Local adapter. Re-export the [exact 0.32.2 source](https://github.com/gimli-rs/object/tree/2d68842893187898e4a6a4190237e42932464345) with only the requested read/write features. Both Wasmer compilers enable `object` defaults, which include an unused compressed debug-section decoder pulling in `ruzstd`. The pinned Git source avoids a dependency cycle with the registry patch. |

The optional LLVM compiler remains an upstream dependency with its own
[license](https://github.com/wasmerio/wasmer/blob/3189527eec99cfea7e6991328509e72ed0bec2e0/lib/compiler-llvm/LICENSE).
The default build uses Cranelift.

When upgrading Wasmer, update the API, middleware, types, compiler and derive
versions together. Recheck the engine lock around `Artifact::new` before
reusing the per-module middleware. Remove each patch once the upstream
dependency is fixed. Before enabling host publication, inspect and audit
the **packaged** lockfile as well as the workspace lockfile.
