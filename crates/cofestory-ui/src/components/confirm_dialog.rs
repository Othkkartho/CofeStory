use leptos::prelude::*;

/// Native modal confirmation dialog following Modern Web Guidance.
///
/// Uses `<dialog>` opened via `showModal()`, `aria-labelledby` pointing at its
/// `<h1>`, and `autofocus` on the safe Cancel button.
#[component]
pub fn ConfirmDialog(
    open: ReadSignal<bool>,
    title: ReadSignal<String>,
    message: ReadSignal<String>,
    confirm_label: &'static str,
    on_confirm: Callback<()>,
    on_cancel: Callback<()>,
) -> impl IntoView {
    let dialog_ref = NodeRef::<leptos::html::Dialog>::new();

    Effect::new(move |_| {
        let should_open = open.get();
        if let Some(el) = dialog_ref.get() {
            #[cfg(target_arch = "wasm32")]
            {
                let dialog: &web_sys::HtmlDialogElement = &el;
                if should_open {
                    if !dialog.open() {
                        let _ = dialog.show_modal();
                    }
                } else if dialog.open() {
                    dialog.close();
                }
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                let _ = (el, should_open);
            }
        }
    });

    let handle_close = move |_| {
        if let Some(el) = dialog_ref.get() {
            #[cfg(target_arch = "wasm32")]
            {
                let dialog: &web_sys::HtmlDialogElement = &el;
                let value = dialog.return_value();
                dialog.set_return_value("");
                if value == "confirm" {
                    on_confirm.run(());
                } else {
                    on_cancel.run(());
                }
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                let _ = el;
            }
        }
    };

    view! {
        <dialog
            node_ref=dialog_ref
            class="confirm-dialog"
            aria-labelledby="confirm-dialog-title"
            on:close=handle_close
        >
            <h1 id="confirm-dialog-title">{move || title.get()}</h1>
            <p>{move || message.get()}</p>
            <form method="dialog" class="dialog-actions">
                <button type="submit" value="cancel" class="btn" autofocus>
                    "취소"
                </button>
                <button type="submit" value="confirm" class="btn btn-danger">
                    {confirm_label}
                </button>
            </form>
        </dialog>
    }
}
