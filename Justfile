host := "x86_64-unknown-linux-gnu"
guest := "wasm32-wasip2"

# Every check a pull request runs.
lint: && sample
    scripts/hygiene.sh
    cargo fmt --all --check
    cargo clippy -p kotton-sdk --features dioxus,desk --all-targets --target {{host}} --locked -- -D warnings
    cargo clippy -p hello --target {{guest}} --locked -- -D warnings
    cargo test -p kotton-sdk --features dioxus --target {{host}} --locked
    cargo build -p kotton-sdk --features dioxus,desk --target {{guest}} --locked

# Build the sample and check that it is a component.
sample:
    cargo build -p hello --target {{guest}} --release --locked
    scripts/check-component.sh target/{{guest}}/release/hello.wasm
