use leptos::prelude::*;
use wasm_bindgen::prelude::wasm_bindgen;

use crate::app::App;
use crate::bootstrap::Bootstrap;

#[wasm_bindgen(start)]
pub fn start() {
    console_error_panic_hook::set_once();

    let bootstrap = read_bootstrap();
    leptos::mount::hydrate_body(move || view! { <App bootstrap=bootstrap.clone()/> });
}

fn read_bootstrap() -> Bootstrap {
    let json = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.get_element_by_id("__portfolio_bootstrap"))
        .and_then(|element| element.text_content())
        .unwrap_or_default();

    serde_json::from_str(&json).unwrap_or_else(|error| {
        leptos::logging::error!("Could not read bootstrap data: {error}");
        Bootstrap::fallback()
    })
}
