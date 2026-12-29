//! The Settings page, a category at a time: what new transfers start with,
//! the accent color and the speed graph, what gannet adds to Windows, what
//! the background agent does by itself, where this PC listens and who may
//! use the agent, updates and how the agent runs. This PC's name, shared
//! folders and received files live in Devices.
//!
//! All switches apply at once. What is typed (the address to listen on and
//! the accounts) is sent with Save, which shows once something was typed:
//! it goes with the rest of the agent's settings file, as read when the page
//! opened. The agent checks it; a refused value shows its message under its
//! own field and nothing typed is lost. A change that applies only after the
//! agent restarts says so, with how to restart this agent.

use gannet_api::SettingField;
use gannet_api::v1::{AgentInfo, UpdateSettingsResponse};
use gpui_kit::assets::IconName as Asset;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, StyledExt as _,
    WindowExt as _,
    alert::Alert,
    button::{Button, ButtonVariants as _},
    h_flex,
    input::{Input, InputEvent, InputState},
    menu::{DropdownMenu as _, PopupMenuItem},
    spinner::Spinner,
    switch::Switch,
    v_flex,
};
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, StatefulInteractiveElement as _, Styled as _,
    Subscription, TestSupportExt as _, Window, div, prelude::FluentBuilder as _, px,
};

use crate::agent_link::AgentLink;
use crate::glass::{Glass, Material};
use crate::palette::Accent;
use crate::prefs;
use crate::settings_model::{SaveError, SettingsValues, restart_note, sentence, service_facts};
use crate::ui::{setting, setting_list};
use crate::updates::Updates;

/// Why nothing came back from the link.
const LINK_ENDED: &str = "the connection to the agent has ended";

/// The categories, as listed on the left.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    NewTransfers,
    Appearance,
    /// What gannet adds to Windows; only there.
    Windows,
    Background,
    Network,
    About,
}

impl Page {
    const ALL: [Self; 6] = [
        Self::NewTransfers,
        Self::Appearance,
        Self::Windows,
        Self::Background,
        Self::Network,
        Self::About,
    ];

    /// The element ID of its entry.
    fn id(self) -> &'static str {
        match self {
            Self::NewTransfers => "settings-page-transfers",
            Self::Appearance => "settings-page-appearance",
            Self::Windows => "settings-page-windows",
            Self::Background => "settings-page-background",
            Self::Network => "settings-page-network",
            Self::About => "settings-page-about",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::NewTransfers => "New transfers",
            Self::Appearance => "Appearance",
            Self::Windows => "Windows",
            Self::Background => "Background",
            Self::Network => "Network and access",
            Self::About => "Updates and about",
        }
    }

    fn icon(self) -> Asset {
        match self {
            Self::NewTransfers => Asset::Copy,
            Self::Appearance => Asset::Palette,
            Self::Windows => Asset::AppWindow,
            Self::Background => Asset::Clock,
            Self::Network => Asset::Shield,
            Self::About => Asset::Info,
        }
    }

    fn help(self) -> &'static str {
        match self {
            Self::NewTransfers => {
                "What every new transfer starts with. Each one can still change it, and its Save \
                 as default sets these too."
            }
            Self::Appearance => "How the window looks on this PC.",
            Self::Windows => {
                "What gannet adds to Explorer and other file managers. Windows 11 has the menu \
                 entries under Show more options."
            }
            Self::Background => {
                "The background agent does the copying and answers other PCs, also while this \
                 window is closed."
            }
            Self::Network => "Rarely changed.",
            Self::About => "gannet and its background agent on this PC.",
        }
    }
}

/// The input of one allowed account.
struct UserInput {
    input: Entity<InputState>,
    _subscription: Subscription,
}

/// The page's state; lives as long as the window.
pub struct SettingsPanel {
    page: Page,
    link: AgentLink,
    updates: Entity<Updates>,
    listen: Entity<InputState>,
    listen_empty: bool,
    /// The listen address field is shown (it is folded to a summary).
    network_open: bool,
    /// The settings as read, for what the page does not show.
    kept: SettingsValues,
    users: Vec<UserInput>,
    loading: bool,
    load_error: Option<String>,
    saving: bool,
    error: Option<SaveError>,
    saved: Option<UpdateSettingsResponse>,
    /// The values as last read or saved, to tell unsaved changes.
    clean: Option<SettingsValues>,
    info: Option<AgentInfo>,
    /// Whether the agent keeps this PC awake while it copies; `None` from
    /// one that can't be told here.
    keep_awake: Option<bool>,
    /// A change to it, or Quit, waits for the agent.
    asking_agent: bool,
    /// Why the last of these, or starting at logon, didn't work.
    agent_error: Option<String>,
    /// Why an entry couldn't be put into Explorer's menu, or taken out.
    #[cfg(windows)]
    menu_error: Option<String>,
    /// Why the shortcut that pastes couldn't be turned on, off or changed.
    #[cfg(windows)]
    paste_error: Option<String>,
    /// While new keys for it are chosen: takes every key press.
    #[cfg(windows)]
    choosing_keys: Option<Subscription>,
    /// Bumped on every load, so a late answer to an earlier one is ignored.
    generation: u64,
    _listen: Subscription,
    _updates: Subscription,
}

impl std::fmt::Debug for SettingsPanel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SettingsPanel")
            .field("loading", &self.loading)
            .field("saving", &self.saving)
            .field("error", &self.error)
            .finish_non_exhaustive()
    }
}

impl SettingsPanel {
    /// An empty panel; [`open`] fills it from the agent.
    pub fn new(
        link: AgentLink,
        updates: Entity<Updates>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let (listen, sub) = make_input("Not listening: this PC only receives", "", window, cx);
        let watch_updates = cx.observe(&updates, |_, _, cx| cx.notify());
        Self {
            page: Page::default(),
            link,
            updates,
            listen,
            listen_empty: true,
            network_open: false,
            kept: SettingsValues::default(),
            users: Vec::new(),
            loading: false,
            load_error: None,
            saving: false,
            error: None,
            saved: None,
            clean: None,
            info: None,
            keep_awake: None,
            asking_agent: false,
            agent_error: None,
            #[cfg(windows)]
            menu_error: None,
            #[cfg(windows)]
            paste_error: None,
            #[cfg(windows)]
            choosing_keys: None,
            generation: 0,
            _listen: sub,
            _updates: watch_updates,
        }
    }

    /// What the page holds now.
    pub fn values(&self, cx: &App) -> SettingsValues {
        let text = |i: &Entity<InputState>| i.read(cx).value().to_string();
        SettingsValues {
            listen: text(&self.listen),
            allowed_users: self.users.iter().map(|u| text(&u.input)).collect(),
            ..self.kept.clone()
        }
    }

    /// Whether the settings are still being read.
    pub fn is_loading(&self) -> bool {
        self.loading
    }

    /// Whether a save waits for the agent.
    pub fn is_saving(&self) -> bool {
        self.saving
    }

    /// Whether a switch of the background agent, or Quit, waits for it.
    pub fn is_asking_agent(&self) -> bool {
        self.asking_agent
    }

    /// Why the last save was refused, if it was.
    pub fn error(&self) -> Option<&SaveError> {
        self.error.as_ref()
    }

    /// The agent's answer to the last save, if it took.
    pub fn saved(&self) -> Option<&UpdateSettingsResponse> {
        self.saved.as_ref()
    }

    /// Whether what is shown differs from what the agent has.
    pub fn has_unsaved_changes(&self, cx: &App) -> bool {
        self.clean.as_ref().is_some_and(|c| *c != self.values(cx))
    }

    /// What to do for the last save to take effect, when it needs a restart.
    pub fn restart_note(&self) -> Option<String> {
        restart_note(self.saved.as_ref()?, self.info.as_ref())
    }

    /// Read the settings from the agent again (what was typed is replaced).
    pub fn load(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.generation += 1;
        let generation = self.generation;
        self.loading = true;
        self.load_error = None;
        self.error = None;
        self.saved = None;
        self.agent_error = None;
        #[cfg(windows)]
        {
            self.choosing_keys = None;
            self.paste_error = None;
            self.menu_error = None;
        }
        self.info = self.link.snapshot().info;
        cx.notify();
        let answer = self.link.settings();
        cx.spawn_in(window, async move |this, cx| {
            let result = answer.await.unwrap_or_else(|_| Err(LINK_ENDED.into()));
            let _ = this.update_in(cx, |this, window, cx| {
                if this.generation != generation {
                    return;
                }
                this.loading = false;
                match result {
                    Ok(s) => {
                        let values = SettingsValues::from_api(&s);
                        this.set_values(&values, window, cx);
                        this.keep_awake = s.keep_awake;
                        this.clean = Some(this.values(cx));
                    }
                    Err(e) => this.load_error = Some(format!("Couldn't read the settings: {e}")),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// The page is shown now. What was typed and not saved is still there;
    /// otherwise the settings are read again.
    pub fn enter(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if !self.has_unsaved_changes(cx) {
            self.network_open = false;
            self.load(window, cx);
        }
    }

    /// Something else is shown now: no keys are waited for any more.
    pub fn leave(&mut self) {
        #[cfg(windows)]
        {
            self.choosing_keys = None;
            self.paste_error = None;
        }
    }

    /// Show one category.
    pub fn show(&mut self, page: Page, cx: &mut Context<'_, Self>) {
        self.leave();
        self.page = page;
        cx.notify();
    }

    /// Show the listen address field unfolded (Network settings…).
    pub fn open_network(&mut self, cx: &mut Context<'_, Self>) {
        self.network_open = true;
        self.show(Page::Network, cx);
    }

    /// Back to what the agent has.
    fn discard(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if let Some(clean) = self.clean.clone() {
            self.set_values(&clean, window, cx);
        }
        self.error = None;
        self.network_open = false;
        cx.notify();
    }

    fn set_values(&mut self, v: &SettingsValues, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.kept = v.clone();
        self.listen
            .update(cx, |i, cx| i.set_value(v.listen.clone(), window, cx));
        self.listen_empty = v.listen.trim().is_empty();
        self.users = v
            .allowed_users
            .iter()
            .map(|u| user_input(u, window, cx))
            .collect();
    }

    /// Check and save everything shown. The agent's answer shows in the
    /// sheet; the page stays open.
    pub fn save(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.saving || self.loading || self.load_error.is_some() {
            return;
        }
        self.error = None;
        self.saved = None;
        self.saving = true;
        cx.notify();
        let sent = self.values(cx);
        let answer = self.link.update_settings(sent.request());
        cx.spawn_in(window, async move |this, cx| {
            let result = answer
                .await
                .unwrap_or_else(|_| Err(SaveError::general(LINK_ENDED)));
            let _ = this.update(cx, |this, cx| {
                this.saving = false;
                // The restart note depends on how the agent runs.
                this.info = this.link.snapshot().info.or(this.info.take());
                match result {
                    Ok(saved) => {
                        this.saved = Some(saved);
                        this.clean = Some(sent);
                    }
                    Err(e) => this.error = Some(e),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// A field was typed in: its error and the last save's note no longer
    /// describe what is shown.
    fn edited(&mut self, input: &Entity<InputState>, cx: &mut Context<'_, Self>) {
        let field = if input == &self.listen {
            self.listen_empty = input.read(cx).value().trim().is_empty();
            Some(SettingField::Listen)
        } else {
            self.users
                .iter()
                .position(|u| &u.input == input)
                .map(SettingField::AllowedUser)
        };
        if field.is_some() && self.error.as_ref().is_some_and(|e| e.field == field) {
            self.error = None;
        }
        self.saved = None;
        cx.notify();
    }

    /// Rows moved: errors that name a row by position no longer fit.
    fn rows_changed(&mut self, cx: &mut Context<'_, Self>) {
        if self
            .error
            .as_ref()
            .is_some_and(|e| matches!(e.field, Some(SettingField::AllowedUser(_))))
        {
            self.error = None;
        }
        self.saved = None;
        cx.notify();
    }

    fn add_user(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let row = user_input("", window, cx);
        row.input.update(cx, |i, cx| i.focus(window, cx));
        self.users.push(row);
        self.rows_changed(cx);
    }

    fn remove_user(&mut self, ix: usize, cx: &mut Context<'_, Self>) {
        if ix < self.users.len() {
            self.users.remove(ix);
            self.rows_changed(cx);
        }
    }

    /// The agent's message for `field`, if the last save was refused there.
    fn field_error(&self, field: SettingField) -> Option<SharedString> {
        self.error
            .as_ref()
            .filter(|e| e.field == Some(field))
            .map(|e| sentence(&e.message).into())
    }

    fn error_line(&self, id: String, text: SharedString, cx: &Context<'_, Self>) -> AnyElement {
        crate::ui::field_error(id, text, cx)
    }

    /// Where other PCs reach this one: a summary, and the address field
    /// behind Change….
    fn render_listen(&self, cx: &Context<'_, Self>) -> AnyElement {
        let listen = self.listen.read(cx).value().to_string();
        let running_on = self
            .info
            .as_ref()
            .map(|i| i.listen.clone())
            .filter(|l| !l.is_empty());
        let refused = self.field_error(SettingField::Listen);
        let open = self.network_open || refused.is_some();
        let summary = match (self.listen_empty, &running_on) {
            (true, Some(at)) => listen_summary(at),
            _ => listen_summary(&listen),
        };
        let help = match (self.listen_empty, running_on) {
            // The agent listens though the file says not to: the command line.
            (true, Some(at)) => format!(
                "The settings file has none, but this run listens on {at}, given on the \
                 agent's command line."
            ),
            (true, None) => "Not listening: other PCs can't copy from this one or receive what \
                             it sends. Enter an address such as 0.0.0.0:7700."
                .to_owned(),
            (false, _) if open => "Address and port other PCs reach this one at while it is \
                                   visible. 0.0.0.0 means every network; 127.0.0.1 only this \
                                   PC. Applies as soon as it is saved."
                .to_owned(),
            (false, _) => "Where other PCs reach this one while it is visible.".to_owned(),
        };
        let control = h_flex()
            .gap_3()
            .child(
                div()
                    .id("settings-listen-summary")
                    .test_support()
                    .child(summary),
            )
            .when(!open, |this| {
                this.child(
                    Button::new("settings-network-change")
                        .small()
                        .label("Change…")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.network_open = true;
                            this.listen.update(cx, |i, cx| i.focus(window, cx));
                            cx.notify();
                        })),
                )
            });
        v_flex()
            .child(setting("Listen on", help, control, cx))
            .when(open, |this| {
                this.child(
                    fields()
                        .child(Input::new(&self.listen).id("settings-listen").small())
                        .when_some(refused, |this, e| {
                            this.child(self.error_line("settings-listen-error".into(), e, cx))
                        }),
                )
            })
            .into_any_element()
    }

    fn render_users(&self, cx: &Context<'_, Self>) -> AnyElement {
        let help = if cfg!(windows) {
            "The account it runs as, administrators, and the accounts added here as NAME or \
             DOMAIN\\NAME. A change takes effect when the agent restarts."
        } else {
            "The account it runs as, and the members of the groups added here as group:NAME. A \
             change takes effect when the agent restarts."
        };
        let rows = self.users.iter().enumerate().map(|(i, row)| {
            v_flex()
                .gap_1()
                .child(
                    h_flex()
                        .gap_2()
                        .child(
                            div().flex_1().min_w_0().child(
                                Input::new(&row.input)
                                    .id(SharedString::from(format!("settings-user-{i}")))
                                    .small(),
                            ),
                        )
                        .child(
                            Button::new(SharedString::from(format!("settings-user-remove-{i}")))
                                .small()
                                .ghost()
                                .icon(IconName::Close)
                                .tooltip("Remove this account")
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.remove_user(i, cx);
                                })),
                        ),
                )
                .when_some(self.field_error(SettingField::AllowedUser(i)), |this, e| {
                    this.child(self.error_line(format!("settings-user-error-{i}"), e, cx))
                })
        });
        let add = Button::new("settings-add-user")
            .small()
            .label(if cfg!(windows) {
                "Add account…"
            } else {
                "Add group…"
            })
            .on_click(cx.listener(|this, _, window, cx| this.add_user(window, cx)));
        v_flex()
            .child(setting("Who may use the agent", help, add, cx))
            .when(!self.users.is_empty(), |this| {
                this.child(fields().children(rows))
            })
            .into_any_element()
    }

    /// Network and access, with Save once something was typed.
    fn render_network(&self, cx: &Context<'_, Self>) -> AnyElement {
        // A refusal about a value this page does not show (it is changed in
        // Devices) shows here.
        let general_error = self
            .error
            .as_ref()
            .filter(|e| {
                !matches!(
                    e.field,
                    Some(SettingField::Listen | SettingField::AllowedUser(_))
                )
            })
            .map(|e| format!("Couldn't save: {}", sentence(&e.message)));
        let restart = self.restart_note();
        let applied = self
            .saved
            .as_ref()
            .filter(|s| !s.restart_needed)
            .map(|s| format!("Saved. {}", sentence(&s.message)).trim().to_owned());
        v_flex()
            .gap_3()
            .child(setting_list(
                [self.render_listen(cx), self.render_users(cx)],
                cx,
            ))
            .when(self.has_unsaved_changes(cx), |this| {
                this.child(
                    h_flex()
                        .gap_2()
                        .justify_end()
                        .child(
                            div()
                                .id("settings-unsaved")
                                .test_support()
                                .text_color(cx.theme().muted_foreground)
                                .child("Not saved yet"),
                        )
                        .child(
                            Button::new("settings-discard")
                                .small()
                                .ghost()
                                .label("Discard")
                                .disabled(self.saving)
                                .on_click(
                                    cx.listener(|this, _, window, cx| this.discard(window, cx)),
                                ),
                        )
                        .child(
                            Button::new("settings-save")
                                .small()
                                .primary()
                                .label("Save")
                                .loading(self.saving)
                                .disabled(self.saving)
                                .on_click(cx.listener(|this, _, window, cx| this.save(window, cx))),
                        ),
                )
            })
            .when_some(general_error, |this, e| {
                this.child(observed(
                    "settings-save-error",
                    Alert::error("save-error", e).small(),
                ))
            })
            .when_some(applied, |this, text| {
                this.child(observed(
                    "settings-saved",
                    Alert::success("saved", text).small(),
                ))
            })
            .when_some(restart, |this, text| {
                this.child(observed(
                    "settings-restart",
                    Alert::warning("restart", text)
                        .small()
                        .title("Saved. Restart the agent to apply it"),
                ))
            })
            .into_any_element()
    }

    /// Updates, and how the agent on this PC runs.
    fn render_about(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        let updates = self.updates.update(cx, |u, cx| u.render_settings(cx));
        let facts = match &self.info {
            Some(info) => service_facts(info),
            None => vec![("Agent", "It has not said yet.".to_owned())],
        };
        let dim = cx.theme().muted_foreground;
        v_flex()
            .gap_3()
            .child(updates)
            .child(
                crate::ui::panel(cx)
                    .px_3()
                    .py_2()
                    .gap_1()
                    .child("Background agent")
                    .children(facts.into_iter().map(|(label, value)| {
                        h_flex()
                            .gap_2()
                            .items_start()
                            .child(div().w(px(110.)).flex_none().text_color(dim).child(label))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .child(crate::model::breakable_path(&value)),
                            )
                    })),
            )
            .into_any_element()
    }

    /// `page`, for which the agent's settings may still be on their way.
    fn render_page(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        let of_agent = matches!(self.page, Page::Background | Page::Network);
        if of_agent && self.loading {
            return h_flex()
                .gap_2()
                .text_color(cx.theme().muted_foreground)
                .child(Spinner::new().small())
                .child("Reading the agent's settings…")
                .into_any_element();
        }
        if let Some(e) = self.load_error.as_ref().filter(|_| of_agent) {
            return Alert::error("settings-load-error", e.clone())
                .small()
                .into_any_element();
        }
        match self.page {
            Page::NewTransfers => render_defaults(cx),
            Page::Appearance => render_appearance(cx),
            Page::Windows => self.render_windows(cx),
            Page::Background => self.render_background(cx),
            Page::Network => self.render_network(cx),
            Page::About => self.render_about(cx),
        }
    }
}

impl Render for SettingsPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let body = self.render_page(cx);
        let theme = cx.theme();
        let pages = Page::ALL
            .into_iter()
            .filter(|page| cfg!(windows) || *page != Page::Windows);
        let list = v_flex()
            .flex_none()
            .w(px(196.))
            .h_full()
            .gap_0p5()
            .p_2()
            .bg(theme.sidebar)
            .children(pages.map(|page| {
                let on = page == self.page;
                let entry = Button::new(page.id())
                    .w_full()
                    .toggled(on)
                    .on_click(cx.listener(move |this, _, _, cx| this.show(page, cx)));
                let entry = if on { entry.primary() } else { entry.ghost() };
                // Its words from the start, not in the middle.
                entry
                    .child(
                        h_flex()
                            .w_full()
                            .gap_2()
                            .text_sm()
                            .child(Icon::new(page.icon()).small())
                            .child(page.label()),
                    )
                    .accessibility_label(page.label())
            }));
        h_flex()
            .size_full()
            .items_stretch()
            .text_sm()
            .child(list)
            .child(
                div()
                    .id(SharedString::from(format!("{}-body", self.page.id())))
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .when_some(crate::glass::sheet_color(cx), |this, color| {
                        this.bg(color).rounded_tl(px(8.))
                    })
                    .overflow_y_scroll()
                    .px_6()
                    .py_4()
                    .child(
                        v_flex()
                            .max_w(px(700.))
                            .gap_3()
                            .child(crate::ui::titled(
                                div().text_base().font_semibold().child(self.page.label()),
                                self.page.help(),
                                cx,
                            ))
                            .child(body),
                    ),
            )
    }
}

/// A row with a switch for `title`, which applies at once.
fn switch_row(
    id: impl Into<SharedString>,
    title: impl Into<SharedString>,
    help: impl Into<SharedString>,
    on: bool,
    change: impl Fn(&bool, &mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    let (id, title, help) = (id.into(), title.into(), help.into());
    let switch = Switch::new(id)
        .accessibility_label(title.clone())
        .checked(on)
        .on_click(change);
    setting(title, help, switch, cx).into_any_element()
}

/// Where the fields of a setting go, below its line.
fn fields() -> gpui_kit::Div {
    v_flex().px_3().pb_3().gap_2()
}

/// What new transfers start with (also set with Save as default on a
/// draft).
fn render_defaults(cx: &Context<'_, SettingsPanel>) -> AnyElement {
    use crate::copy_form::{Defaults, POLICIES, policy_help};
    let d = prefs::current(cx).defaults.unwrap_or_default();
    let policy = gannet_api::copy::parse_conflict(&d.on_conflict).unwrap_or_default();
    let chosen = POLICIES.iter().find(|(p, _)| *p == policy);
    let policies =
        Button::new("settings-default-policy")
            .small()
            .w(px(150.))
            .dropdown_caret(true)
            .label(chosen.map_or("", |(_, t)| t))
            .dropdown_menu(move |menu, _, _| {
                POLICIES.into_iter().fold(menu, |menu, (p, t)| {
                    menu.item(PopupMenuItem::new(t).checked(p == policy).on_click(
                        move |_, _, cx| {
                            prefs::update(cx, |prefs| {
                                prefs
                                    .defaults
                                    .get_or_insert_with(Default::default)
                                    .on_conflict = p.name().to_owned();
                            });
                        },
                    ))
                })
            });
    let row = |key: &'static str,
               title: &'static str,
               help: &'static str,
               on: bool,
               set: fn(&mut Defaults, bool)| {
        let change = move |on: &bool, _: &mut Window, cx: &mut App| {
            prefs::update(cx, |p| {
                set(p.defaults.get_or_insert_with(Default::default), *on);
            });
        };
        switch_row(
            format!("settings-default-{key}"),
            title,
            help,
            on,
            change,
            cx,
        )
    };
    let rows = [
        setting("If files exist", policy_help(policy), policies, cx).into_any_element(),
        row(
            "verify",
            "Read back",
            "Read every copy from the target again and check it. Takes longer.",
            d.verify,
            |d, on| d.verify = on,
        ),
        row(
            "hash",
            "Compare by contents",
            "Tell equal files by reading both, not by size and time. Takes longer.",
            d.compare_hash,
            |d, on| d.compare_hash = on,
        ),
        row(
            "created",
            "Keep created time",
            "Modified times are always kept.",
            d.keep_created,
            |d, on| d.keep_created = on,
        ),
        row(
            "attributes",
            "Keep attributes",
            "Read-only, hidden and others.",
            d.keep_attributes,
            |d, on| d.keep_attributes = on,
        ),
        row(
            "resume",
            "Auto-resume",
            "Go on by itself after a restart.",
            !d.no_auto_resume,
            |d, on| d.no_auto_resume = !on,
        ),
        row(
            "checksums",
            "Save checksums",
            "A list of checksums beside the files, once all are there.",
            d.save_checksums,
            |d, on| d.save_checksums = on,
        ),
    ];
    v_flex()
        .gap_2()
        .child(setting_list(rows, cx))
        .child(
            h_flex().child(
                Button::new("settings-default-reset")
                    .small()
                    .ghost()
                    .label("Reset to gannet's defaults")
                    .on_click(|_, _, cx| prefs::update(cx, |p| p.defaults = None)),
            ),
        )
        .into_any_element()
}

/// The accent color, and whether the speed graph glides. Both are kept on
/// this PC.
fn render_appearance(cx: &Context<'_, SettingsPanel>) -> AnyElement {
    let now = prefs::current(cx);
    let theme = cx.theme();
    let swatches = Accent::ALL.map(|accent| {
        let color = accent.swatch();
        // A ring around the one chosen, and its name beside them.
        div()
            .p_0p5()
            .rounded_full()
            .border_2()
            .border_color(if accent == now.accent {
                theme.foreground
            } else {
                gpui_kit::transparent_black()
            })
            .child(
                crate::ui::filled(
                    Button::new(SharedString::from(format!(
                        "settings-accent-{}",
                        accent.name()
                    ))),
                    color,
                    cx,
                )
                .size(px(18.))
                .rounded_full()
                .toggled(accent == now.accent)
                .tooltip(accent.label())
                .on_click(move |_, window, cx| {
                    prefs::update(cx, |p| p.accent = accent);
                    crate::palette::apply(window, cx);
                }),
            )
    });
    let accents = h_flex()
        .gap_1()
        .child(
            div()
                .mr_2()
                .text_color(theme.muted_foreground)
                .child(now.accent.label()),
        )
        .children(swatches);
    let glass = now.glass;
    // One of a few looks, applied at once.
    let look = |id: String, label: String, new: Glass| {
        crate::ui::segment(SharedString::from(id), label, new == glass, cx).on_click(
            move |_, window, cx| {
                prefs::update(cx, |p| p.glass = new);
                crate::palette::apply(window, cx);
            },
        )
    };
    let materials = Material::all().into_iter().map(|material| {
        look(
            format!("settings-glass-{}", material.name()),
            material.label().to_owned(),
            Glass { material, ..glass },
        )
    });
    let parts = [(false, "Whole window"), (true, "Frame only")].map(|(frame_only, label)| {
        look(
            format!("settings-glass-frame-{frame_only}"),
            label.to_owned(),
            Glass {
                frame_only,
                ..glass
            },
        )
    });
    let tints = Glass::TINTS.map(|tint| {
        look(
            format!("settings-glass-tint-{tint}"),
            format!("{tint}%"),
            Glass { tint, ..glass },
        )
    });
    let mut rows = vec![
        setting(
            "Accent color",
            "For what is selected, the main buttons and progress.",
            accents,
            cx,
        )
        .into_any_element(),
    ];
    rows.push(
        setting(
            "Window background",
            "What lies behind the transfers and settings.",
            crate::ui::segments(cx).children(materials),
            cx,
        )
        .into_any_element(),
    );
    if glass.on() {
        rows.push(
            setting(
                "Where it shows",
                "Frame only: transfers stay on a solid sheet.",
                crate::ui::segments(cx).children(parts),
                cx,
            )
            .into_any_element(),
        );
        rows.push(
            setting(
                "Tint",
                "How much of gannet's gray lies over it: less shows more of it.",
                crate::ui::segments(cx).children(tints),
                cx,
            )
            .into_any_element(),
        );
    }
    rows.push(switch_row(
        "settings-smooth-graph",
        "Smooth speed graph",
        "Turn it off on a slow PC: the graph then moves in steps and takes less \
         processing power.",
        !now.no_smooth_graph,
        |on, _, cx| prefs::update(cx, |p| p.no_smooth_graph = !on),
        cx,
    ));
    setting_list(rows, cx).into_any_element()
}

impl SettingsPanel {
    /// What the agent does by itself, and its end.
    fn render_background(&self, cx: &Context<'_, Self>) -> AnyElement {
        // Windows starts and stops a service.
        let service = self.info.as_ref().map(|i| i.service.as_str());
        let service = service.filter(|s| !s.is_empty());
        let at_logon = service.is_none().then(|| {
            switch_row(
                "settings-agent-logon",
                "Start when I log in",
                "So other PCs can reach this one without the window.",
                crate::autostart::at_logon(),
                cx.listener(|this, on: &bool, _, cx| {
                    let done = crate::autostart::set_at_logon(*on);
                    this.agent_error = done.err().map(|e| format!("Couldn't change this: {e}"));
                    cx.notify();
                }),
                cx,
            )
        });
        let awake = self.keep_awake.map(|on| {
            const AWAKE: &str = "Keep this PC awake";
            let switch = Switch::new("settings-keep-awake")
                .accessibility_label(AWAKE)
                .checked(on)
                .disabled(self.asking_agent)
                .on_click(cx.listener(|this, on: &bool, _, cx| this.set_keep_awake(*on, cx)));
            setting(AWAKE, "Only while files are copied.", switch, cx).into_any_element()
        });
        let end = match service {
            Some(name) => setting(
                "Windows service",
                format!("It runs as {name}, which Windows starts and stops."),
                div(),
                cx,
            ),
            None => setting(
                QUIT,
                quit_note(shortcut_on()),
                Button::new("settings-quit")
                    .small()
                    .label(QUIT)
                    .loading(self.asking_agent)
                    .disabled(self.asking_agent)
                    .on_click(cx.listener(|this, _, window, cx| this.quit(window, cx))),
                cx,
            ),
        };
        let rows = at_logon.into_iter().chain(awake);
        v_flex()
            .gap_2()
            .child(setting_list(rows.chain([end.into_any_element()]), cx))
            .when_some(self.agent_error.clone(), |this, e| {
                this.child(self.error_line("settings-agent-error".into(), e.into(), cx))
            })
            .into_any_element()
    }

    fn set_keep_awake(&mut self, on: bool, cx: &mut Context<'_, Self>) {
        self.asking_agent = true;
        self.agent_error = None;
        cx.notify();
        let saving = self.link.change_settings(move |s| s.keep_awake = Some(on));
        cx.spawn(async move |this, cx| {
            let result = saving.await;
            let _ = this.update(cx, |this, cx| {
                this.asking_agent = false;
                match result {
                    Ok(saved) => this.keep_awake = saved.settings.and_then(|s| s.keep_awake),
                    Err(e) => this.agent_error = Some(format!("Couldn't change this: {e}")),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Stop the agent and close the window; asks first if that interrupts
    /// something.
    fn quit(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(loses) = crate::agent_update::quitting_interrupts(&self.link.snapshot()) else {
            self.quit_now(cx);
            return;
        };
        let this = cx.weak_entity();
        window.open_alert_dialog(cx, move |alert, _, _| {
            let this = this.clone();
            alert
                .title("Quit gannet now?")
                .description(loses)
                .ok_text("Quit")
                .cancel_text("Keep running")
                .show_cancel(true)
                .on_ok(move |_, _, cx| {
                    let _ = this.update(cx, |this, cx| this.quit_now(cx));
                    true
                })
        });
    }

    fn quit_now(&mut self, cx: &mut Context<'_, Self>) {
        self.asking_agent = true;
        self.agent_error = None;
        cx.notify();
        let answer = self.link.quit_agent();
        cx.spawn(async move |this, cx| {
            let result = answer.await.unwrap_or_else(|_| Err(LINK_ENDED.into()));
            let _ = this.update(cx, |this, cx| {
                this.asking_agent = false;
                match result {
                    Ok(()) => cx.quit(),
                    Err(e) => this.agent_error = Some(format!("Couldn't stop the agent: {e}")),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// gannet's entries in Explorer's context menu, and the shortcut that
    /// pastes.
    #[cfg(windows)]
    fn render_windows(&self, cx: &Context<'_, Self>) -> AnyElement {
        use crate::explorer_menu::{COPY, PASTE};
        let entries = [
            (
                "copy",
                COPY,
                "In the right-click menu of files and folders.",
            ),
            (
                "paste",
                PASTE,
                "In the right-click menu of folders, drives and the space in them.",
            ),
        ];
        let entries = entries.map(|(id, entry, place)| {
            switch_row(
                format!("settings-menu-{id}"),
                entry.text,
                place,
                entry.is_on(),
                cx.listener(move |this, on: &bool, _, cx| {
                    let done = crate::explorer_menu::set(&entry, *on);
                    this.menu_error = done.err().map(|e| format!("Couldn't change the menu: {e}"));
                    cx.notify();
                }),
                cx,
            )
        });
        v_flex()
            .gap_2()
            .child(setting_list(
                entries.into_iter().chain([self.render_paste(cx)]),
                cx,
            ))
            .when_some(self.menu_error.clone(), |this, e| {
                this.child(self.error_line("settings-menu-error".into(), e.into(), cx))
            })
            .when_some(self.paste_error.clone(), |this, e| {
                this.child(self.error_line("settings-paste-error".into(), e.into(), cx))
            })
            .into_any_element()
    }

    /// The page is not listed elsewhere.
    #[cfg(not(windows))]
    fn render_windows(&self, _: &Context<'_, Self>) -> AnyElement {
        div().into_any_element()
    }

    /// The shortcut that pastes with gannet: a switch, and its keys.
    #[cfg(windows)]
    fn render_paste(&self, cx: &Context<'_, Self>) -> AnyElement {
        const TITLE: &str = "Paste with a shortcut";
        if self.choosing_keys.is_some() {
            let cancel = Button::new("settings-paste-cancel")
                .small()
                .label("Cancel")
                .on_click(cx.listener(|this, _, _, cx| {
                    this.leave();
                    cx.notify();
                }));
            // Windows gives a press of taken keys only to that program.
            let help = "Press the new keys. Esc keeps the ones before. If nothing happens, \
                        another program has taken these keys.";
            return setting(TITLE, help, cancel, cx).into_any_element();
        }
        let own = prefs::current(cx).paste_keys;
        let usual = crate::shortcut::Shortcut::default();
        let keys = own.clone().unwrap_or_default();
        let help = format!(
            "Copy files with Ctrl+C as usual, then press {keys} in Explorer or Arke: gannet \
             copies them into the open folder. Ctrl+V stays as it is."
        );
        let label = keys.to_string();
        let control = h_flex()
            .gap_2()
            .when(own.is_some(), |this| {
                this.child(
                    Button::new("settings-paste-usual")
                        .small()
                        .ghost()
                        .label(format!("Back to {usual}"))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.paste_error = crate::paste::change_keys(&usual, cx).err();
                            cx.notify();
                        })),
                )
            })
            .child(
                Button::new("settings-paste-change")
                    .small()
                    .label(label)
                    .tooltip("Change these keys")
                    .on_click(cx.listener(|this, _, _, cx| this.choose_keys(cx))),
            )
            .child(
                Switch::new("settings-paste-key")
                    .accessibility_label(TITLE)
                    .checked(crate::paste::key_on())
                    .on_click(cx.listener(move |this, on: &bool, _, cx| {
                        this.paste_error = crate::paste::set_key(*on, &keys).err();
                        cx.notify();
                    })),
            );
        setting(TITLE, help, control, cx).into_any_element()
    }

    /// Take the next keys pressed in the window as the shortcut, before
    /// anything else gets them.
    #[cfg(windows)]
    fn choose_keys(&mut self, cx: &mut Context<'_, Self>) {
        self.paste_error = None;
        let this = cx.weak_entity();
        self.choosing_keys = Some(cx.intercept_keystrokes(move |event, _, cx| {
            let keys = event.keystroke.clone();
            let _ = this.update(cx, |this, cx| {
                if this.choosing_keys.is_none() {
                    return;
                }
                cx.stop_propagation();
                if keys.key == "escape" {
                    this.choosing_keys = None;
                    this.paste_error = None;
                } else if let Some(pressed) = crate::shortcut::Shortcut::pressed(&keys) {
                    let changed = pressed.and_then(|k| crate::paste::change_keys(&k, cx));
                    // After a refusal, others can be pressed right away.
                    if changed.is_ok() {
                        this.choosing_keys = None;
                    }
                    this.paste_error = changed.err();
                }
                cx.notify();
            });
        }));
        cx.notify();
    }
}

/// Whether the shortcut that pastes waits for its keys, without a window.
fn shortcut_on() -> bool {
    #[cfg(windows)]
    return crate::paste::key_on();
    #[cfg(not(windows))]
    false
}

/// The button that stops the agent too. On a Mac, "Quit gannet" is what the
/// menu bar calls ending this program alone.
const QUIT: &str = if cfg!(target_os = "macos") {
    "Quit and stop the agent"
} else {
    "Quit gannet"
};

/// What Quit does, beside its button.
fn quit_note(shortcut: bool) -> String {
    let mut text = "Stops the agent and closes this window. Copies that aren't done go on when \
                    gannet starts again."
        .to_owned();
    if shortcut {
        text += " The shortcut that pastes stays on and starts the agent when you use it.";
    }
    text
}

/// "Port 7700 · all networks": where `listen` lets other PCs in.
pub fn listen_summary(listen: &str) -> String {
    let listen = listen.trim();
    if listen.is_empty() {
        return "Not listening".to_owned();
    }
    let (host, port) = match listen.rsplit_once(':') {
        Some((h, p)) if !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()) => (h, p),
        _ => return listen.to_owned(),
    };
    let host = host.trim_start_matches('[').trim_end_matches(']');
    let reach = match host {
        "0.0.0.0" | "::" | "" => "all networks".to_owned(),
        "127.0.0.1" | "::1" | "localhost" => "this PC only".to_owned(),
        other => format!("only on {other}"),
    };
    format!("Port {port} \u{b7} {reach}")
}

/// `child` under element ID `id`, which UI tests can find.
fn observed(id: &'static str, child: impl IntoElement) -> AnyElement {
    div().id(id).test_support().child(child).into_any_element()
}

/// A text input reporting its edits to the panel; Enter saves.
fn make_input(
    placeholder: &str,
    text: &str,
    window: &mut Window,
    cx: &mut Context<'_, SettingsPanel>,
) -> (Entity<InputState>, Subscription) {
    let placeholder = placeholder.to_owned();
    let input = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
    if !text.is_empty() {
        input.update(cx, |i, cx| i.set_value(text.to_owned(), window, cx));
    }
    let sub = cx.subscribe_in(
        &input,
        window,
        |this: &mut SettingsPanel, input, event: &InputEvent, window, cx| match event {
            InputEvent::Change => this.edited(input, cx),
            InputEvent::PressEnter { .. } => this.save(window, cx),
            _ => {}
        },
    );
    (input, sub)
}

fn user_input(text: &str, window: &mut Window, cx: &mut Context<'_, SettingsPanel>) -> UserInput {
    let placeholder = if cfg!(windows) {
        "DOMAIN\\name"
    } else {
        "group:name"
    };
    let (input, sub) = make_input(placeholder, text, window, cx);
    UserInput {
        input,
        _subscription: sub,
    }
}

#[cfg(test)]
mod tests {
    use super::listen_summary;

    #[test]
    fn the_listen_address_is_summed_up_for_people() {
        assert_eq!(
            listen_summary("0.0.0.0:7700"),
            "Port 7700 \u{b7} all networks"
        );
        assert_eq!(listen_summary("[::]:7700"), "Port 7700 \u{b7} all networks");
        assert_eq!(
            listen_summary("127.0.0.1:7742"),
            "Port 7742 \u{b7} this PC only"
        );
        assert_eq!(
            listen_summary("192.168.0.5:7700"),
            "Port 7700 \u{b7} only on 192.168.0.5"
        );
        assert_eq!(listen_summary(" "), "Not listening");
    }
}
