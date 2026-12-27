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

## The shared look

`kotton_sdk::look::css()` is one style sheet: the colours of Kotton's own screens for a light
and a dark window, their spacing and text sizes, and the styles of a row, a button, a sidebar,
a panel that asks a question, and an empty list. An app that wants it sends it with
`render::commit_css` before it first draws, with its own rules after it. An app that does not
call it carries none of it, and `just sample` holds that for the sample.

## Build the sample

```sh
cargo build -p hello --target wasm32-wasip2 --release
```

The component is `target/wasm32-wasip2/release/hello.wasm`. `rust-toolchain.toml` names
the compiler and the target, and `rustup` installs both.

## Checks

`just lint` runs every check but the sign-off, which its own workflow holds: the text rules in `scripts/hygiene.sh`,
formatting, clippy, the tests, a build of the kit for `wasm32-wasip2`, and the sample.
`just sample` builds the sample alone, checks that it is a component, and that it carries
none of the shared look. Install `just` with
`cargo install just --locked --version 1.60.0`.

## Where the contract is defined

The contract's definition lives in
[kottonllc/kotton](https://github.com/kottonllc/kotton), beside the sandbox host. A check
that holds this copy equal to it does not exist yet.

This copy is from commit `f061cc562f4f69be02d799b6879698493d384d6e` of kottonllc/kotton, the merge of its
[pull request 1192](https://github.com/kottonllc/kotton/pull/1192).

## Contributing

Contributions follow kottonllc/kotton's
[CONTRIBUTING.md](https://github.com/kottonllc/kotton/blob/main/CONTRIBUTING.md), and
every commit is signed off by its author (`git commit -s`).

## Licence

Apache-2.0. See [LICENSE](LICENSE).
