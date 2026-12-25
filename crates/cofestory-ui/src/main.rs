#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code, unused_variables))]

mod api;
mod app;
mod components;

fn main() {
    #[cfg(target_arch = "wasm32")]
    {
        console_error_panic_hook::set_once();
        install_context_menu_guard();
        if let Some(el) = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.get_element_by_id("app-loading"))
        {
            el.remove();
        }
        leptos::mount::mount_to_body(app::App);
    }
}

#[cfg(target_arch = "wasm32")]
fn install_context_menu_guard() {
    use wasm_bindgen::JsCast;
    use wasm_bindgen::closure::Closure;

    let Some(doc) = web_sys::window().and_then(|w| w.document()) else {
        return;
    };

    let handler =
        Closure::<dyn FnMut(web_sys::MouseEvent)>::wrap(Box::new(|ev: web_sys::MouseEvent| {
            // Keep native context menu only on editable text controls for copy/paste.
            let is_editable = ev
                .target()
                .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
                .map(|el| {
                    let tag = el.tag_name().to_ascii_uppercase();
                    tag == "INPUT" || tag == "TEXTAREA"
                })
                .unwrap_or(false);
            if !is_editable {
                ev.prevent_default();
            }
        }));

    let _ = doc.add_event_listener_with_callback("contextmenu", handler.as_ref().unchecked_ref());
    handler.forget();
}
