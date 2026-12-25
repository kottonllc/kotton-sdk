// SPDX-License-Identifier: Apache-2.0
/// Rebuilds the bindings when the contract changes.
fn main() {
    println!("cargo:rerun-if-changed=wit/kotton-app.wit");
}
