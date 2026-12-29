//! What lies behind the window's contents, chosen in Settings > Appearance and
//! applied at once. The system draws it (Mica, a blur of what is behind the
//! window), or gannet itself does (a soft gradient), which works everywhere.
//!
//! From the back to the front: the material, which the system draws; a tint
//! of the window's color over all of it; and what lies on it, in thin white
//! and black instead of grays. Dialogs, menus and tooltips stay solid, as
//! they lie over text.

use gpui_kit::component::Theme;
use gpui_kit::{
    App, Background, Hsla, Styled as _, Window, WindowBackgroundAppearance, black,
    linear_color_stop, linear_gradient, rgb, white,
};

/// What shows through the window.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Material {
    /// Nothing.
    #[default]
    Solid,
    /// A soft gradient in the accent color, which gannet draws.
    Color,
    /// The wallpaper's colors (Windows 11).
    Mica,
    /// The same, stronger.
    MicaAlt,
    /// What is behind the window, blurred.
    Blur,
}

impl Material {
    /// All, also those only another system has.
    const EVERY: [Self; 5] = [
        Self::Solid,
        Self::Color,
        Self::Mica,
        Self::MicaAlt,
        Self::Blur,
    ];

    /// Those this system has.
    pub fn all() -> Vec<Self> {
        let mut all = vec![Self::Solid, Self::Color];
        if has_mica() {
            all.extend([Self::Mica, Self::MicaAlt]);
        }
        if can_blur() {
            all.push(Self::Blur);
        }
        all
    }

    /// Its name in the preferences file.
    pub fn name(self) -> &'static str {
        match self {
            Self::Solid => "solid",
            Self::Color => "color",
            Self::Mica => "mica",
            Self::MicaAlt => "mica-alt",
            Self::Blur => "blur",
        }
    }

    /// Its name in the window.
    pub fn label(self) -> &'static str {
        match self {
            Self::Solid => "Solid",
            Self::Color => "Color",
            Self::Mica => "Mica",
            Self::MicaAlt => "Mica Alt",
            Self::Blur => "Blur",
        }
    }

    fn appearance(self) -> WindowBackgroundAppearance {
        match self {
            Self::Solid | Self::Color => WindowBackgroundAppearance::Opaque,
            Self::Mica => WindowBackgroundAppearance::MicaBackdrop,
            Self::MicaAlt => WindowBackgroundAppearance::MicaAltBackdrop,
            Self::Blur => WindowBackgroundAppearance::Blurred,
        }
    }
}

/// Whether this Windows has Mica as gpui asks for it: from the 2022 update of
/// Windows 11 on (build 22621). Below that the window would only be
/// see-through.
#[cfg(windows)]
#[allow(unsafe_code)]
fn has_mica() -> bool {
    use windows_sys::Wdk::System::SystemServices::RtlGetVersion;
    use windows_sys::Win32::System::SystemInformation::OSVERSIONINFOW;

    static HAS: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *HAS.get_or_init(|| {
        let mut version = OSVERSIONINFOW {
            dwOSVersionInfoSize: size_of::<OSVERSIONINFOW>() as u32,
            ..Default::default()
        };
        // SAFETY: `version` is a structure of the size it says, written
        // during the call.
        let status = unsafe { RtlGetVersion(&mut version) };
        status == 0 && version.dwBuildNumber >= 22621
    })
}

/// Mica is part of Windows.
#[cfg(not(windows))]
fn has_mica() -> bool {
    false
}

/// Whether the system can blur what is behind the window. If not, gpui would
/// make the window see-through, and text on it hard to read.
#[cfg(not(target_os = "linux"))]
fn can_blur() -> bool {
    true
}

/// Whether the desktop can blur what is behind the window: it says so on
/// Wayland. gpui has no blur on X11.
#[cfg(target_os = "linux")]
fn can_blur() -> bool {
    use wayland_client::globals::{GlobalListContents, registry_queue_init};
    use wayland_client::protocol::wl_registry::{Event, WlRegistry};
    use wayland_client::{Connection, Dispatch, QueueHandle};

    struct Ignore;
    impl Dispatch<WlRegistry, GlobalListContents> for Ignore {
        fn event(
            _: &mut Self,
            _: &WlRegistry,
            _: Event,
            _: &GlobalListContents,
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
        }
    }

    static CAN: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *CAN.get_or_init(|| {
        let Ok(connection) = Connection::connect_to_env() else {
            return false;
        };
        let Ok((globals, _queue)) = registry_queue_init::<Ignore>(&connection) else {
            return false;
        };
        globals.contents().with_list(|all| {
            all.iter().any(|global| {
                // The two that gpui knows.
                [
                    "ext_background_effect_manager_v1",
                    "org_kde_kwin_blur_manager",
                ]
                .contains(&global.interface.as_str())
            })
        })
    })
}

/// The look chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Glass {
    /// What shows through.
    pub material: Material,
    /// Only through the frame: the title bar, the bottom line and the list
    /// of settings. Transfers and settings themselves lie on a solid sheet.
    pub frame_only: bool,
    /// How much of the window's own color lies over it, in percent.
    pub tint: u8,
}

impl Default for Glass {
    fn default() -> Self {
        Self {
            material: Material::Solid,
            frame_only: false,
            tint: 40,
        }
    }
}

impl Glass {
    /// The tints offered.
    pub const TINTS: [u8; 6] = [0, 20, 40, 60, 75, 90];

    /// As kept in the preferences file.
    pub fn text(self) -> String {
        let part = if self.frame_only { "frame" } else { "window" };
        format!("{} {part} {}", self.material.name(), self.tint)
    }

    /// Read what [`text`](Self::text) wrote.
    pub fn parse(text: &str) -> Option<Self> {
        let mut words = text.split_whitespace();
        let name = words.next()?;
        let material = Material::EVERY.into_iter().find(|m| m.name() == name)?;
        let frame_only = words.next()? == "frame";
        let tint = words.next()?.parse().ok().filter(|t| *t <= 100)?;
        Some(Self {
            material,
            frame_only,
            tint,
        })
    }

    /// Whether something lies behind the window's contents.
    pub fn on(self) -> bool {
        self.material != Material::Solid
    }

    /// Whether the window lets through what the system draws behind it.
    fn see_through(self) -> bool {
        self.material.appearance() != WindowBackgroundAppearance::Opaque
    }
}

/// The look to show: solid if this system doesn't have the one chosen.
fn now(cx: &App) -> Glass {
    cx.try_global::<crate::prefs::Prefs>()
        .map(|p| p.glass)
        .filter(|glass| Material::all().contains(&glass.material))
        .unwrap_or_default()
}

/// The color all of the window has: a tint if something shows through.
pub fn window_color(cx: &App) -> Background {
    let glass = now(cx);
    let theme = Theme::global(cx);
    let solid = theme.background;
    let tint = f32::from(glass.tint) / 100.;
    match glass.material {
        Material::Solid => solid.into(),
        Material::Color => {
            let [near, far] = gradient(solid, theme.primary, tint);
            linear_gradient(
                135.,
                linear_color_stop(near, 0.),
                linear_color_stop(far, 1.),
            )
        }
        _ => solid.opacity(tint).into(),
    }
}

/// The two ends of the gradient: from the accent to its neighbor among the
/// colors. Never so strong that text on it gets hard to read.
fn gradient(solid: Hsla, accent: Hsla, tint: f32) -> [Hsla; 2] {
    let far = Hsla {
        h: (accent.h + 0.17).fract(),
        l: accent.l * 0.8,
        ..accent
    };
    let mix = |color: Hsla, most: f32| solid.blend(color.opacity((1. - tint) * most));
    [mix(accent, 0.6), mix(far, 0.45)]
}

/// What lies raised on the window: a thin light in a little of the accent,
/// so that it takes on what is behind it too.
fn light_of(accent: Hsla, share: f32) -> Hsla {
    accent.blend(white().opacity(0.4)).opacity(share)
}

/// How much of that light the segment that holds has. It is weaker than the
/// accent of selected rows, and white text on it stays easy to read.
const HELD: f32 = 0.4;

/// The color of the title bar and the bottom line, if not the theme's.
pub fn bar_color(cx: &App) -> Option<Hsla> {
    // On the whole window they are set off a little; as a frame the sheet
    // between them does that.
    now(cx).on().then(|| match now(cx).frame_only {
        true => gpui_kit::transparent_black(),
        false => black().opacity(0.16),
    })
}

/// The solid sheet that transfers and settings lie on, if only the frame
/// lets something through.
pub fn sheet_color(cx: &App) -> Option<Hsla> {
    let glass = now(cx);
    (glass.on() && glass.frame_only).then(|| Theme::global(cx).background)
}

/// The empty part of bars and switches, if not the usual color.
pub fn track_color(cx: &App) -> Option<Hsla> {
    let glass = now(cx);
    (glass.on() && !glass.frame_only).then(|| black().opacity(TRACK))
}

/// How much black the empty part of bars and switches has.
const TRACK: f32 = 0.34;

/// What stands still (a paused bar, the dot of a hidden PC), if not the
/// usual gray.
pub fn idle_color(cx: &App) -> Option<Hsla> {
    let glass = now(cx);
    (glass.on() && !glass.frame_only).then(|| light_of(Theme::global(cx).primary, HELD))
}

/// Give the window the look chosen. Call it after the theme is set, which
/// this changes.
pub fn apply(window: &mut Window, cx: &mut App) {
    let glass = now(cx);
    if glass.on() {
        Theme::update(cx, |theme| {
            let none = gpui_kit::transparent_black();
            theme.sidebar = none;
            theme.title_bar_border = none;
            theme.status_bar_border = none;
            if glass.frame_only {
                return;
            }
            let light = |share: f32| white().opacity(share);
            let accent = theme.primary;
            let raised = |share: f32| light_of(accent, share);
            // What lies flat on the window has its color already.
            let colors = &mut theme.colors;
            for color in [
                &mut colors.table,
                &mut colors.table_head,
                &mut colors.table_foot,
                &mut colors.list,
                &mut colors.list_head,
                &mut colors.tab_bar,
                &mut colors.accordion,
            ] {
                *color = none;
            }
            theme.table_even = light(0.025);
            theme.list_even = light(0.025);
            theme.table_hover = light(0.07);
            theme.list_hover = light(0.07);
            theme.group_box = light(0.05);
            theme.muted = light(0.06);
            theme.border = light(0.11);
            theme.button = raised(0.17);
            theme.button_hover = raised(0.27);
            theme.button_active = raised(0.11);
            theme.secondary = raised(0.17);
            theme.secondary_hover = raised(0.27);
            theme.secondary_active = raised(0.11);
            // The segment that holds: Copy or Move, All or Active.
            theme.tab_active = raised(HELD);
            theme.accent = light(0.09);
            theme.switch = light(0.26);
            // Gray text fades first on something bright.
            theme.muted_foreground = rgb(0xb9bdc4).into();
        });
    }
    backdrop(window, glass.material);
    // The library paints the window's color below everything, and has no
    // root yet while the window is made.
    window.defer(cx, move |window, cx| {
        let Some(Some(root)) = window.root::<gpui_kit::base::Root>() else {
            return;
        };
        root.update(cx, |root, cx| {
            let below = &mut root.style().background;
            *below = glass
                .see_through()
                .then(|| gpui_kit::transparent_black().into());
            cx.notify();
        });
        window.refresh();
    });
}

/// Ask the system for `material`, also when the window has another already.
fn backdrop(window: &Window, material: Material) {
    #[cfg(windows)]
    windows_backdrop(window);
    // gpui sets Mica and the others in two ways, and doesn't take one back
    // when it sets the other.
    window.set_background_appearance(WindowBackgroundAppearance::Opaque);
    window.set_background_appearance(material.appearance());
}

/// Keep what Windows draws dark when Windows itself is switched to light or
/// back: gannet's window is always dark, but gpui follows Windows.
#[cfg(windows)]
pub fn stay_dark<T: 'static>(
    window: &mut Window,
    cx: &mut gpui_kit::Context<'_, T>,
) -> gpui_kit::Subscription {
    cx.observe_window_appearance(window, |_, window, cx| {
        // gpui sets its own right after this.
        window
            .spawn(cx, async move |cx| {
                let _ = cx.update(|window, _| set_dark(window));
            })
            .detach();
    })
}

#[cfg(windows)]
fn set_dark(window: &Window) {
    use windows_sys::Win32::Graphics::Dwm::DWMWA_USE_IMMERSIVE_DARK_MODE;
    set_attribute(window, DWMWA_USE_IMMERSIVE_DARK_MODE as u32, 1);
}

/// No Mica, and what the system draws in dark.
#[cfg(windows)]
fn windows_backdrop(window: &Window) {
    use windows_sys::Win32::Graphics::Dwm::{DWMSBT_NONE, DWMWA_SYSTEMBACKDROP_TYPE};
    set_dark(window);
    set_attribute(window, DWMWA_SYSTEMBACKDROP_TYPE as u32, DWMSBT_NONE);
}

/// Set one of the window's attributes that take a number.
#[cfg(windows)]
#[allow(unsafe_code)]
fn set_attribute(window: &Window, what: u32, value: i32) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return;
    };
    let RawWindowHandle::Win32(h) = handle.as_raw() else {
        return;
    };
    // SAFETY: `h.hwnd` is this window's live handle, and the attributes set
    // here take four bytes, read during the call. Older Windows refuse those
    // they don't know.
    unsafe {
        DwmSetWindowAttribute(
            h.hwnd.get() as _,
            what,
            std::ptr::from_ref(&value).cast(),
            4,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_look_is_kept_and_read_again() {
        for material in Material::EVERY {
            for frame_only in [false, true] {
                let glass = Glass {
                    material,
                    frame_only,
                    tint: 40,
                };
                assert_eq!(Glass::parse(&glass.text()), Some(glass));
            }
        }
        assert_eq!(Glass::parse("fog window 40"), None);
        assert_eq!(Glass::parse("blur window 140"), None);
    }

    /// How bright a solid color is to the eye, from 0 to 1 (WCAG).
    fn brightness(color: Hsla) -> f32 {
        let c = gpui_kit::Rgba::from(color);
        let part = |v: f32| match v <= 0.04045 {
            true => v / 12.92,
            false => ((v + 0.055) / 1.055).powf(2.4),
        };
        0.2126 * part(c.r) + 0.7152 * part(c.g) + 0.0722 * part(c.b)
    }

    fn contrast(a: Hsla, b: Hsla) -> f32 {
        let (a, b) = (brightness(a) + 0.05, brightness(b) + 0.05);
        a.max(b) / a.min(b)
    }

    #[test]
    fn the_segment_that_holds_is_seen_and_read_in_every_accent() {
        let solid: Hsla = rgb(0x1e1f22).into();
        for accent in crate::palette::Accent::ALL {
            let color = accent.swatch();
            for tint in Glass::TINTS {
                // Black is about what Mica makes of a dark wallpaper.
                let tint = f32::from(tint) / 100.;
                let [near, far] = gradient(solid, color, tint);
                for behind in [near, far, black().blend(solid.opacity(tint))] {
                    let track = behind.blend(black().opacity(TRACK));
                    let held = track.blend(light_of(color, HELD));
                    let text = contrast(white(), held);
                    assert!(text >= 4.5, "{accent:?} {tint}: text {text}");
                    let seen = contrast(held, track);
                    assert!(seen >= 1.5, "{accent:?} {tint}: seen {seen}");
                }
            }
        }
    }
}
