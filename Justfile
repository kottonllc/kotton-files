guest := "wasm32-wasip2"

# Every check but the sign-off, which its own workflow holds.
lint: && build
    scripts/hygiene.sh
    cargo fmt --check
    cargo clippy --all-targets --locked -- -D warnings
    cargo clippy --target {{guest}} --locked -- -D warnings
    cargo test --locked

# What ships: the component, held to the kit's check and to what Files may reach.
build:
    cargo build --target {{guest}} --release --locked
    scripts/component.sh target/{{guest}}/release/app.wasm
