// SPDX-License-Identifier: Apache-2.0
//! hello, a Kotton app.
//!
//! It draws one line on the surface the host hands it at launch, and reaches nothing
//! else, because `manifest.toml` asks for nothing.

use kotton_sdk::prelude::*;

#[component]
fn App() -> Element {
    rsx! {
        p { "hello" }
    }
}

// `app!` implements every export the host calls.
kotton_sdk::app!(App);
