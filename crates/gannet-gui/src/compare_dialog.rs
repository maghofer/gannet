//! Compare folders: which has the originals, and which is their copy. The
//! agent does it, as a check without a list; this only starts it.

use gannet_api::v1::CompareFoldersRequest;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Sizable as _, WindowExt as _,
    button::{Button, ButtonVariants as _},
    h_flex, v_flex,
};
use gpui_kit::{
    App, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, Styled as _, Task, Window, div, prelude::FluentBuilder as _, px,
};
use std::rc::Rc;

use crate::agent_link::AgentLink;
use crate::check_dialog::{OnStart, WIDTH, render_place};
use crate::picker::{self, Ask, Remember};

/// The dialog's content.
pub struct CompareDialog {
    link: AgentLink,
    /// The folders picked, or empty.
    original: String,
    copy: String,
    starting: bool,
    error: Option<String>,
    on_start: OnStart,
    /// Dropped with the dialog.
    _work: Option<Task<()>>,
}

impl std::fmt::Debug for CompareDialog {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CompareDialog")
            .field("original", &self.original)
            .field("copy", &self.copy)
            .finish_non_exhaustive()
    }
}

/// One of the two folders.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    Original,
    Copy,
}

impl CompareDialog {
    fn folder(&mut self, side: Side) -> &mut String {
        match side {
            Side::Original => &mut self.original,
            Side::Copy => &mut self.copy,
        }
    }

    fn choose(&mut self, side: Side, window: &mut Window, cx: &mut Context<'_, Self>) {
        let (title, words, remember) = match side {
            Side::Original => ("Folder with the originals", "Compare", Remember::From),
            Side::Copy => ("Copy to compare", "Compare with", Remember::To),
        };
        let ask = Ask::folder(title, "Use this folder", words)
            .remembering(remember)
            .starting(self.folder(side));
        let this = cx.weak_entity();
        picker::open(ask, window, cx, move |paths, _, cx| {
            if let Some(folder) = paths.into_iter().next() {
                let _ = this.update(cx, |this, cx| {
                    *this.folder(side) = folder.to_string_lossy().into_owned();
                    this.error = None;
                    cx.notify();
                });
            }
        });
    }

    fn is_ready(&self) -> bool {
        !(self.starting || self.original.is_empty() || self.copy.is_empty())
    }

    /// Start it; the dialog closes once the agent has taken it.
    fn start(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if !self.is_ready() {
            return;
        }
        self.starting = true;
        self.error = None;
        let answer = self.link.compare_folders(CompareFoldersRequest {
            original: self.original.clone(),
            copy: self.copy.clone(),
        });
        self._work = Some(cx.spawn_in(window, async move |this, cx| {
            let result = answer
                .await
                .unwrap_or_else(|_| Err("the connection to the agent has ended".into()));
            let _ = this.update_in(cx, |this, window, cx| {
                this.starting = false;
                match result {
                    Ok(id) => {
                        let on_start = this.on_start.clone();
                        window.close_dialog(cx);
                        window.defer(cx, move |window, cx| on_start(id, window, cx));
                    }
                    Err(e) => this.error = Some(format!("Couldn't compare them: {e}")),
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn change(&self, side: Side, id: &'static str, cx: &Context<'_, Self>) -> Button {
        let chosen = match side {
            Side::Original => &self.original,
            Side::Copy => &self.copy,
        };
        Button::new(id)
            .label(match chosen.is_empty() {
                true => "Choose folder…",
                false => "Change folder…",
            })
            .disabled(self.starting)
            .on_click(cx.listener(move |this, _, window, cx| this.choose(side, window, cx)))
    }
}

impl Render for CompareDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        v_flex()
            .id("compare-dialog")
            .w_full()
            .gap_3()
            .text_sm()
            .child(div().text_color(cx.theme().muted_foreground).child(
                "Reads every file from both folders and compares the contents. \
                 No file is changed.",
            ))
            .child(render_place(
                "compare-original",
                "Original",
                self.original.clone(),
                self.change(Side::Original, "compare-change-original", cx),
                cx,
            ))
            .child(render_place(
                "compare-copy",
                "Copy",
                self.copy.clone(),
                self.change(Side::Copy, "compare-change-copy", cx),
                cx,
            ))
            .when_some(self.error.clone(), |this, e| {
                this.child(crate::ui::field_error("compare-error", e, cx))
            })
            .child(
                h_flex()
                    .gap_2()
                    .pt_2()
                    .border_t_1()
                    .border_color(cx.theme().border)
                    .justify_end()
                    .child(
                        Button::new("compare-cancel")
                            .small()
                            .label("Cancel")
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    )
                    .child(
                        Button::new("compare-start")
                            .small()
                            .primary()
                            .label("Compare")
                            .loading(self.starting)
                            .disabled(!self.is_ready())
                            .on_click(cx.listener(|this, _, window, cx| this.start(window, cx))),
                    ),
            )
    }
}

/// Open the dialog with these folders (empty: to be chosen); `on_start` gets
/// the job.
pub fn open(
    link: AgentLink,
    original: String,
    copy: String,
    window: &mut Window,
    cx: &mut App,
    on_start: impl Fn(u64, &mut Window, &mut App) + 'static,
) {
    let view: Entity<CompareDialog> = cx.new(|_| CompareDialog {
        link,
        original,
        copy,
        starting: false,
        error: None,
        on_start: Rc::new(on_start),
        _work: None,
    });
    window.open_dialog(cx, move |dialog, _, _| {
        let enter = view.clone();
        dialog
            .title("Compare folders")
            .w(px(WIDTH))
            .on_ok(move |_, window, cx| {
                enter.update(cx, |v, cx| v.start(window, cx));
                false
            })
            .child(view.clone())
    });
}
