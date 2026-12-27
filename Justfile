# This machine's own triple.
host := `rustc -vV | sed -n 's/^host: //p'`
guest := "wasm32-wasip2"

# Every check but the sign-off, which its own workflow holds.
lint: && sample
    scripts/hygiene.sh
    cargo fmt --all --check
    cargo clippy -p kotton-sdk --features dioxus,desk --all-targets --target {{host}} --locked -- -D warnings
    cargo clippy -p hello --target {{guest}} --locked -- -D warnings
    cargo test -p kotton-sdk --features dioxus --target {{host}} --locked
    cargo build -p kotton-sdk --features dioxus,desk --target {{guest}} --locked

# Build the sample, and check that it is a component and carries none of the look it did not ask for.
sample:
    cargo build -p hello --target {{guest}} --release --locked
    scripts/check-component.sh target/{{guest}}/release/hello.wasm
    ! grep -aqF -e '--side-row-height' target/{{guest}}/release/hello.wasm
