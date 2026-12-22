#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code, unused_variables))]

mod api;
mod app;
mod components;

fn main() {
    #[cfg(target_arch = "wasm32")]
    {
        console_error_panic_hook::set_once();
        if let Some(el) = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.get_element_by_id("app-loading"))
        {
            el.remove();
        }
        leptos::mount::mount_to_body(app::App);
    }
}
