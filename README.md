# kotton-sdk

The kit for writing Kotton apps. A Kotton app is a WebAssembly component that runs in a
sandbox on its owner's machine and reaches only what that person approved. The kit gives
it the contract, Rust bindings and wrappers for it, and a Dioxus renderer.

| Path | What it is |
|---|---|
| `sdk/wit/kotton-app.wit` | the contract, package `kotton:app` |
| `sdk/` | the `kotton-sdk` crate |
| `examples/hello/` | the smallest app |

## The two worlds

| World | Who it is for | Imports |
|---|---|---|
| `app` | every app | `surface`, `files`, `apps` |
| `desk` | the one app a person designates to draw their screen | everything in `app`, and `layer-surface`, `identity`, `devices`, `roots`, `network` |

A crate builds against `app` unless it enables the `desk` feature. The feature grants
nothing: the host links the desk's interfaces only for the app the person designated, and
any other component that imports one does not start.

## Build the sample

```sh
cargo build -p hello --target wasm32-wasip2 --release
```

The component is `target/wasm32-wasip2/release/hello.wasm`. `rust-toolchain.toml` names
the compiler and the target, and `rustup` installs both.

## Checks

`just lint` runs every check but the sign-off, which its own workflow holds: the text rules in `scripts/hygiene.sh`,
formatting, clippy, the tests, a build of the kit for `wasm32-wasip2`, and the sample.
`just sample` builds the sample alone and checks that it is a component. Install `just`
with `cargo install just --locked --version 1.60.0`.

## Where the contract is defined

The contract's definition will live in
[kottonllc/kotton](https://github.com/kottonllc/kotton), beside the sandbox host. A check
will then hold this copy equal to it. That check does not exist yet.

This copy is from commit `6f1d1d1` of kottonllc/kotton, the head of its
[pull request 1138](https://github.com/kottonllc/kotton/pull/1138). Once that pull request
lands, the merge commit will be named here instead.

## Contributing

Contributions follow kottonllc/kotton's
[CONTRIBUTING.md](https://github.com/kottonllc/kotton/blob/main/CONTRIBUTING.md), and
every commit is signed off by its author (`git commit -s`).

## Licence

Apache-2.0. See [LICENSE](LICENSE).
