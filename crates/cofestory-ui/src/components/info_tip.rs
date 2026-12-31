use leptos::prelude::*;

/// Compact `!` toggletip button that reveals specialist field guidance on hover, focus, or click/tap.
///
/// Follows Modern Web Guidance (`tooltip`): uses a `<button type="button">` trigger paired with a
/// `role="tooltip"` floating note positioned directly beside the trigger, dismissible via Escape
/// or leaving focus/hover, and hoverable for magnification users.
#[component]
pub fn InfoTip(id: &'static str, label: &'static str, text: &'static str) -> impl IntoView {
    let pinned = RwSignal::new(false);
    let hovered = RwSignal::new(false);
    let align_end = RwSignal::new(false);
    let wrap_ref = NodeRef::<leptos::html::Span>::new();
    let open = Memo::new(move |_| pinned.get() || hovered.get());

    let update_align = move || {
        let Some(el) = wrap_ref.get_untracked() else {
            return;
        };
        let rect = el.get_bounding_client_rect();
        let vw = web_sys::window()
            .and_then(|w| w.inner_width().ok())
            .and_then(|v| v.as_f64())
            .unwrap_or(1024.0);
        align_end.set(rect.left() + 272.0 > vw - 16.0);
    };

    view! {
        <span
            node_ref=wrap_ref
            class="info-tip-wrap"
            on:mouseenter=move |_| {
                update_align();
                hovered.set(true);
            }
            on:mouseleave=move |_| hovered.set(false)
            on:focusin=move |_| update_align()
            on:focusout=move |_| pinned.set(false)
            on:keydown=move |ev: web_sys::KeyboardEvent| {
                if ev.key() == "Escape" {
                    pinned.set(false);
                    hovered.set(false);
                }
            }
        >
            <button
                type="button"
                class="info-tip-btn"
                aria-label=label
                aria-expanded=move || if open.get() { "true" } else { "false" }
                aria-describedby=id
                on:click=move |ev| {
                    ev.prevent_default();
                    ev.stop_propagation();
                    update_align();
                    pinned.update(|v| *v = !*v);
                }
            >
                "!"
            </button>
            <span
                id=id
                role="tooltip"
                class=move || {
                    match (open.get(), align_end.get()) {
                        (true, true) => "info-tip-bubble open align-end",
                        (true, false) => "info-tip-bubble open",
                        (false, true) => "info-tip-bubble align-end",
                        (false, false) => "info-tip-bubble",
                    }
                }
                aria-hidden=move || if open.get() { "false" } else { "true" }
            >
                {text}
            </span>
        </span>
    }
}
