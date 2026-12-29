//! Bar settings: per-section reset logic.

use super::*;

pub(super) unsafe fn reset_section(h: HWND, s: usize) {
    use i18n::style::{self as st, Style};
    if bar_settings_locked() && s != 7 {
        RESET_ARMED.set(false);
        InvalidateRect(h, null(), 0);
        return; // the policy forbids changing bar settings: their reset too, as in `activate`
    }
    macro_rules! off {
        ($($o:expr),*) => {{ $(crate::set_opt($o, 0));* }};
    }
    match s {
        0 => st::set_style(Style::Dock),
        1 => {
            st::set_autohide_mode(st::AutoHide::Off);
            crate::set_opt(Opt::AppIconPx, 28);
            crate::set_opt(Opt::Spacing, 1);
            crate::set_opt(Opt::FontPct, 85);
            reload_icons();
            refresh_buttons();
        }
        2 => {
            off!(Opt::TrayIconPx, Opt::NoLang, Opt::NoNet);
            crate::set_opt(Opt::NoSound, 1);
            st::set_tray_all(false);
        }
        3 => {
            clock_format::reset();
            off!(Opt::NoClock, Opt::CalClock, Opt::CalNoReminders, Opt::CalNoNotifs);
        }
        4 => {
            off!(Opt::NoSnip, Opt::PrtScWindows, Opt::ShotNoClip, Opt::ShotNoFile, Opt::ShotFormat, Opt::ShotQuality, Opt::RecNoSound, Opt::RecMic);
            crate::set_opt(Opt::ShotAlways, 1);
            crate::set_opt(Opt::PrtScRegion, 1);
        }
        _ => return,
    }
    second::invalidate();
    relook(true);
    RESET_ARMED.set(false);
    InvalidateRect(h, null(), 0);
}

/// Every bar setting back to its default: the Reset section's row and its corner button.
pub(super) unsafe fn reset_everything() {
    clock_format::reset();
    preferences::reset();
    i18n::style::reset_all();
    crate::OPTS.iter().for_each(|o| crate::set_opt(o.0, 0));
    crate::barmon::set_chosen("");
    crate::set_power_shown(true);
    crate::set_stick(false);
    crate::tiler::stop();
    _ = std::fs::remove_file(crate::barmenu::file()); // the menu's order and the lock go back to their own defaults too
    _ = std::fs::remove_file(crate::arrange::lock_file());
    crate::arrange::LOCK.store(0xFF, Relaxed);
    second::set_enabled(true);
    second::invalidate();
    reset_shown();
    crate::refresh_windows();
    relook(true);
}


