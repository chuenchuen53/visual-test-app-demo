use gpui_kit::component::ActiveTheme;
use gpui_kit::{
    App, ElementId, InteractiveElement, IntoElement, ObjectFit, ParentElement, Styled, StyledImage,
    div, img, px,
};

pub fn render_image(url: String, max_width: f32, cx: &App) -> impl IntoElement {
    let border = cx.theme().border;
    let muted = cx.theme().muted_foreground;
    let radius = cx.theme().radius;
    div()
        .id(ElementId::Name(format!("server-image-frame-{url}").into()))
        .w_full()
        .max_w(px(max_width))
        .flex()
        .justify_center()
        .child(
            img(url.clone())
                .id(ElementId::Name(format!("server-image-{url}").into()))
                .object_fit(ObjectFit::Contain)
                .max_w_full()
                .with_loading(move || {
                    div()
                        .w_full()
                        .h(px(160.0))
                        .p_4()
                        .rounded(radius)
                        .border_1()
                        .border_color(border)
                        .text_color(muted)
                        .child("Loading image…")
                        .into_any_element()
                })
                .with_fallback(move || {
                    div()
                        .w_full()
                        .h(px(120.0))
                        .p_4()
                        .rounded(radius)
                        .border_1()
                        .border_color(border)
                        .text_color(muted)
                        .child("Couldn't load image.")
                        .into_any_element()
                }),
        )
}
