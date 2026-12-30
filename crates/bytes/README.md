# AIngle Wasmer bytes

This MIT-licensed compatibility library preserves the guest and host
MessagePack representation, including legacy enum tags. The library name
remains `aingle_middleware_bytes` so existing guest re-exports still work.
Consumers that directly use the original crate should use the guest re-export
or the renamed dependency to avoid distinct Rust types.

Adapted from [the AIngle middleware compatibility sources](https://github.com/ApiliumCode/aingle/tree/89229a5f503d108b699f3b96c355b15cb3bb2ade/crates/aingle_sqlite/vendor/aingle_middleware_bytes).
See [LICENSE](LICENSE). Package this crate with the Wasmer workspace before
publishing dependents. Registry archives resolve the actual library through
a versioned dependency, without a workspace patch.
