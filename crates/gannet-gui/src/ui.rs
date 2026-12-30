//! Small pieces every form uses, so they look and behave the same.

use gpui_kit::component::{
    ActiveTheme as _, Icon, IconName, Sizable as _,
    button::{Button, ButtonCustomVariant, ButtonVariants as _},
    h_flex,
    input::{InputState, Position},
    v_flex,
};
use gpui_kit::{
    AnyElement, App, Entity, Hsla, InteractiveElement as _, IntoElement, ParentElement as _,
    Pixels, SharedString, Size, Styled as _, TestSupportExt as _, Window, WindowButton,
    WindowButtonLayout, WindowControls, div, prelude::FluentBuilder as _, px, size,
};

/// The room for what the window shows: without the shadow around it, which
/// is part of the window where gannet draws its own frame (Linux).
pub fn content_size(window: &Window) -> Size<Pixels> {
    let around = gpui_kit::component::window_paddings(window);
    let all = window.viewport_size();
    size(
        all.width - around.left - around.right,
        all.height - around.top - around.bottom,
    )
}

/// What the title bar keeps for its start edge and the window's own buttons:
/// only for those that are drawn, so nothing is left free beside them.
pub fn title_bar_kept(window: &Window, cx: &App) -> Pixels {
    if cfg!(target_os = "macos") {
        // The system draws them, over the start edge: the library keeps 80
        // there, and 0.75 rem more in full screen.
        let full_screen = if window.is_fullscreen() {
            window.rem_size() * 0.75
        } else {
            px(0.)
        };
        return px(86.) + full_screen;
    }
    // A desktop that draws the title bar itself has its buttons there.
    let drawn_here = !cfg!(target_os = "linux")
        || matches!(
            window.window_decorations(),
            gpui_kit::Decorations::Client { .. }
        );
    let buttons = if drawn_here {
        window_buttons(cx.button_layout(), window.window_controls())
    } else {
        0
    };
    px(18.) + gpui_kit::component::TITLE_BAR_HEIGHT * buttons as f32
}

/// How many buttons the title bar draws: Linux desktops say which they want
/// (`layout`) and which they can do (`supported`).
fn window_buttons(layout: Option<WindowButtonLayout>, supported: WindowControls) -> usize {
    let drawn = |button: &WindowButton| match button {
        WindowButton::Minimize => supported.minimize,
        WindowButton::Maximize => supported.maximize,
        WindowButton::Close => true,
    };
    let all = [
        WindowButton::Minimize,
        WindowButton::Maximize,
        WindowButton::Close,
    ];
    match layout {
        Some(l) => (l.left.iter().chain(&l.right).flatten())
            .filter(|b| drawn(b))
            .count(),
        None => all.iter().filter(|b| drawn(b)).count(),
    }
}

/// A field's error under it: the danger color and an icon, as the form
/// field draws its own, so errors never rest on color alone. `id` lets UI
/// tests find it.
pub fn field_error(
    id: impl Into<SharedString>,
    text: impl Into<SharedString>,
    cx: &App,
) -> AnyElement {
    h_flex()
        .id(id.into())
        .test_support()
        .min_w_0()
        .gap_1()
        .text_xs()
        .text_color(cx.theme().danger)
        .child(Icon::new(IconName::CircleX).xsmall())
        .child(div().min_w_0().child(text.into()))
        .into_any_element()
}

/// Put `text` in a path input and show its end, the folder the path names
/// (a long path otherwise shows only its drive and first folders). Moving
/// the cursor there also focuses the input, so this is for a path the user
/// just picked.
pub fn set_path(input: &Entity<InputState>, text: &str, window: &mut Window, cx: &mut App) {
    let end = Position::new(0, text.encode_utf16().count() as u32);
    input.update(cx, |i, cx| {
        i.set_value(text.to_owned(), window, cx);
        i.set_cursor_position(end, window, cx);
    });
}

/// One of a few views to choose from, as a flat button: the one shown has
/// the color of a selected row (`selected` would give it that of a button
/// held down).
pub fn choice(
    id: impl Into<gpui_kit::ElementId>,
    label: impl Into<SharedString>,
    on: bool,
) -> Button {
    let button = Button::new(id).small().label(label);
    if on { button.primary() } else { button.ghost() }
}

/// A few choices of which one holds, side by side on a dark strip; each is a
/// [`segment`].
pub fn segments(cx: &App) -> gpui_kit::Div {
    h_flex()
        .flex_none()
        .gap_0p5()
        .p_0p5()
        .rounded(cx.theme().radius_lg)
        .bg(crate::palette::semantic(cx).track)
}

/// One of [`segments`]: the one that holds is raised, in gray (with a little
/// of the accent where something shows through the window), as the accent is
/// for what is selected in lists and for the main buttons.
pub fn segment(
    id: impl Into<gpui_kit::ElementId>,
    label: impl Into<SharedString>,
    on: bool,
    cx: &App,
) -> Button {
    let button = Button::new(id).small().label(label).toggled(on);
    if !on {
        return button.ghost();
    }
    filled(button, cx.theme().tab_active, cx)
}

/// `button` in one color, also under the pointer: it can't be chosen more
/// than it is.
pub fn filled(button: Button, color: Hsla, cx: &App) -> Button {
    button
        .custom(
            ButtonCustomVariant::new(cx)
                .color(color)
                .foreground(cx.theme().tab_active_foreground)
                .hover(color)
                .active(color),
        )
        // The library thins a color of one's own out.
        .bg(color)
}

/// A surface a little lighter than the window, for what belongs together.
pub fn panel(cx: &App) -> gpui_kit::Div {
    v_flex()
        .min_w_0()
        .rounded(cx.theme().radius_lg)
        .bg(cx.theme().group_box)
}

/// A title with a line below it that says what it is about.
pub fn titled(title: impl IntoElement, help: impl IntoElement, cx: &App) -> gpui_kit::Div {
    v_flex().flex_1().min_w_0().child(title).child(
        div()
            .text_xs()
            .text_color(cx.theme().muted_foreground)
            .child(help),
    )
}

/// A setting in a [`setting_list`]: what it is, what it does, and its
/// control at the end.
pub fn setting(
    title: impl IntoElement,
    help: impl IntoElement,
    control: impl IntoElement,
    cx: &App,
) -> gpui_kit::Div {
    h_flex()
        .px_3()
        .py_2()
        .gap_4()
        .child(titled(title, help, cx))
        .child(h_flex().flex_none().gap_2().child(control))
}

/// Settings that belong together, with a line between each two.
pub fn setting_list(rows: impl IntoIterator<Item = AnyElement>, cx: &App) -> gpui_kit::Div {
    let line = cx.theme().border;
    panel(cx).children(rows.into_iter().enumerate().map(|(ix, row)| {
        div()
            .when(ix > 0, |this| this.border_t_1().border_color(line))
            .child(row)
    }))
}

/// Whether a device is on the network now, as a dot.
pub fn online_dot(online: bool, cx: &App) -> impl IntoElement + use<> {
    let sem = crate::palette::semantic(cx);
    div()
        .flex_none()
        .size_2()
        .rounded_full()
        .bg(if online { sem.done } else { sem.idle })
}

/// The height of [`failed_badge`].
pub const BADGE_HEIGHT: f32 = 17.;

/// `text` on red, for what failed: it stands out on the accent too, where
/// text in red doesn't read.
pub fn failed_badge(text: String, cx: &App) -> gpui_kit::Div {
    badge(text, crate::palette::semantic(cx).failed, cx)
}

/// `text` on `color`, which is one that dark text reads on.
pub fn badge(text: String, color: Hsla, cx: &App) -> gpui_kit::Div {
    div()
        .flex_none()
        .px_1p5()
        .rounded(px(3.))
        .bg(color)
        .text_color(cx.theme().danger_foreground)
        .text_size(px(12.))
        .line_height(px(BADGE_HEIGHT))
        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
        .child(text)
}

/// A flat bar with `text` on it.
pub fn bar(share: f32, text: String, color: Hsla, cx: &App) -> gpui_kit::Div {
    let sem = crate::palette::semantic(cx);
    div()
        .relative()
        .w_full()
        .h(px(15.))
        .bg(sem.track)
        .border_1()
        .border_color(cx.theme().border)
        .child(
            div()
                .absolute()
                .left_0()
                .top_0()
                .bottom_0()
                .w(gpui_kit::relative(share.clamp(0., 1.)))
                .bg(color),
        )
        .child(
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(11.5))
                .line_height(px(13.))
                .text_color(gpui_kit::white())
                .child(text),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn room_only_for_the_buttons_drawn() {
        let all = WindowControls::default();
        assert_eq!(window_buttons(None, all), 3);
        // A desktop set to show only Close.
        let only_close = WindowButtonLayout {
            left: [None; 3],
            right: [Some(WindowButton::Close), None, None],
        };
        assert_eq!(window_buttons(Some(only_close), all), 1);
        // One that can neither minimize nor maximize.
        let neither = WindowControls {
            minimize: false,
            maximize: false,
            ..all
        };
        assert_eq!(window_buttons(None, neither), 1);
        // Buttons on both sides.
        let both = WindowButtonLayout {
            left: [Some(WindowButton::Close), None, None],
            right: [
                Some(WindowButton::Minimize),
                Some(WindowButton::Maximize),
                None,
            ],
        };
        assert_eq!(window_buttons(Some(both), all), 3);
        assert_eq!(window_buttons(Some(both), neither), 1);
    }
}
