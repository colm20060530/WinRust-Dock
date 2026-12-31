use super::*;

static WAS_MAX: Mutex<Vec<usize>> = Mutex::new(Vec::new());
// generation of the newest switch request: an older request that finishes late must not steal the foreground back;
// every minimize from a button toggle bumps it too, so an in-flight restore cannot undo the minimize
static SWITCH_GEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// SetForegroundWindow that also works when the request comes from a keyboard hook (we have not "received input" then).
pub(crate) unsafe fn force_fg(hw: HWND) {
    winrust_common::fg::force(hw);
}

// Covers ShowWindowAsync / switch-thread lag so rapid clicks alternate cleanly without the GetDoubleClickTime() lockout (#1507).
pub(super) const PENDING_MS: u32 = 250;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ToggleAction { Minimize, Restore }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct LastToggle { pub(super) window: usize, pub(super) action: ToggleAction, pub(super) prev_fg: usize, pub(super) at: u32 }

thread_local! { static LAST_TOGGLE: Cell<Option<LastToggle>> = const { Cell::new(None) }; }

pub(super) fn choose_toggle(last: Option<LastToggle>, window: usize, active_now: bool, iconic_now: bool, fg: usize, now: u32) -> ToggleAction {
    let pending = last.filter(|l| l.window == window && now.wrapping_sub(l.at) <= PENDING_MS);
    match pending {
        Some(l) if l.action == ToggleAction::Minimize => ToggleAction::Restore,
        Some(l) if iconic_now || active_now || fg == 0 || fg == l.prev_fg => ToggleAction::Minimize,
        _ if active_now => ToggleAction::Minimize,
        _ => ToggleAction::Restore,
    }
}

/// Toggles a single-window button: rapid clicks alternate Minimize/Restore immediately instead of being swallowed.
pub(crate) unsafe fn toggle_window(w: HWND, fg: HWND, active_now: bool) {
    let iconic_now = IsIconic(w) != 0;
    let now = GetMessageTime() as u32;
    let action = choose_toggle(LAST_TOGGLE.take(), w as usize, active_now, iconic_now, fg as usize, now);
    LAST_TOGGLE.set(Some(LastToggle { window: w as usize, action, prev_fg: fg as usize, at: now }));
    match action {
        ToggleAction::Minimize => {
            SWITCH_GEN.fetch_add(1, Relaxed);
            minimize(if active_now { fg } else { w });
        }
        ToggleAction::Restore => bring(w),
    }
}

pub(crate) fn clear_toggle() { LAST_TOGGLE.take(); }

/// Records that `w` is being minimized from a maximized state, so `bring` returns it maximized.
pub(crate) unsafe fn note_minimize(w: HWND) {
    let mut v = WAS_MAX.lock().unwrap_or_else(|e| e.into_inner());
    v.retain(|&x| x != w as usize && IsWindow(x as HWND) != 0);
    if IsZoomed(w) != 0 {
        v.push(w as usize);
    }
}

/// Minimizes a window as the Windows taskbar does: the app gets the command and can act on it, for example go to the tray
/// (#2319). A window that may not be sent it (an administrator's program) is minimized directly.
pub(crate) unsafe fn minimize(w: HWND) {
    if w.is_null() || winrust_common::desktop::is_desktop(w) { return; }
    note_minimize(w);
    if PostMessageW(w, WM_SYSCOMMAND, SC_MINIMIZE as usize, 0) == 0 {
        ShowWindowAsync(w, SW_MINIMIZE);
    }
}

/// Restore minimized targets once, keeping blocking work off the bar thread.
pub(crate) unsafe fn bring(w: HWND) { switch_to(w, false); }

/// Drag hover skips the forced foreground fallback.
pub(crate) unsafe fn bring_fast(w: HWND) { switch_to(w, true); }

unsafe fn switch_to(w: HWND, fast: bool) {
    let req_gen = SWITCH_GEN.fetch_add(1, Relaxed) + 1;
    super::transition::clear();
    if IsIconic(w) == 0 && IsWindowVisible(w) != 0 {
        let from = GetForegroundWindow();
        if from == w { return; }
        if !fast { super::transition::begin(from, w); }
        if SetForegroundWindow(w) != 0 { return; }
        // A refused immediate activation still switches via bring_ex below.
        // Keep the composition until its timer fires or a newer switch starts.
    }
    let mut pid = 0u32;
    GetWindowThreadProcessId(w, &mut pid);
    if pid == windows_sys::Win32::System::Threading::GetCurrentProcessId() {
        return bring_ex(w, fast, 0); // our own windows take the foreground on the bar's thread (fg::force)
    }
    // One worker thread per click instead of one shared serial queue: previously a single slow window
    // (IsHungAppWindow taking seconds, or a synchronous ShowWindow waiting on D3D restore) blocked every
    // click behind it, so clicking Helium after another busy window appeared to ignore the click.
    let raw = w as usize;
    if std::thread::Builder::new().name("switch".into()).spawn(move || unsafe { bring_ex(raw as HWND, fast, req_gen) }).is_err() {
        bring_ex(w, fast, 0);
    }
}

fn take_maximized(w: HWND) -> bool {
    let mut v = WAS_MAX.lock().unwrap_or_else(|e| e.into_inner());
    let Some(i) = v.iter().position(|&x| x == w as usize) else { return false };
    v.swap_remove(i);
    true
}

pub(crate) unsafe fn restore_card(w: HWND) {
    ShowWindowAsync(w, if take_maximized(w) { SW_SHOWMAXIMIZED } else { SW_RESTORE });
}

unsafe fn bring_ex(w: HWND, fast: bool, epoch: u64) {
    let latest = || epoch == 0 || SWITCH_GEN.load(Relaxed) == epoch;
    // queued on the switch thread, the window may have closed or been minimized again before its turn came
    if IsWindow(w) == 0 || !latest() {
        return;
    }
    if IsIconic(w) == 0 {
        if GetForegroundWindow() != w && latest() {
            force_fg(w);
        }
        return;
    }

    // Let DWM compose the first frame. Forcing transitions off and invalidating
    // the whole client on restore exposed stale Chromium video / empty frames.
    let mut placement: WINDOWPLACEMENT = zeroed();
    placement.length = size_of::<WINDOWPLACEMENT>() as u32;
    let system_max = GetWindowPlacement(w, &mut placement) != 0 && placement.flags & 2 != 0;
    if !latest() { return; }
    let remembered = take_maximized(w);
    if IsHungAppWindow(w) != 0 {
        if latest() { ShowWindowAsync(w, restore_mode(remembered, system_max)); }
        return;
    }
    if !latest() { return; }
    ShowWindow(w, restore_mode(remembered, system_max));
    if latest() && GetForegroundWindow() != w && SetForegroundWindow(w) == 0 && !fast && latest() {
        force_fg(w);
    }
}

// SW_RESTORE honours WPF_RESTORETOMAXIMIZED. Only override it if Windows
// lost that flag after the Dock minimized a maximized window.
fn restore_mode(remembered: bool, system_max: bool) -> i32 {
    if remembered && !system_max { SW_SHOWMAXIMIZED } else { SW_RESTORE }
}

#[test]
fn restore_mode_respects_native_placement() {
    assert_eq!(restore_mode(false,false), SW_RESTORE);
    assert_eq!(restore_mode(true,false), SW_SHOWMAXIMIZED);
    assert_eq!(restore_mode(false,true), SW_RESTORE);
    assert_eq!(restore_mode(true,true), SW_RESTORE);
}

/// Restores and raises every window in a snap group together, bringing `focus` (if live) to the front last.
pub(crate) unsafe fn bring_group(members: &[HWND], focus: Option<HWND>) {
    let live: Vec<HWND> = members.iter().copied().filter(|&w| IsWindow(w) != 0).collect();
    if live.is_empty() {
        return;
    }
    let last = focus.filter(|w| live.contains(w)).or_else(|| live.last().copied());
    for &w in &live {
        if Some(w) != last {
            bring(w);
        }
    }
    if let Some(w) = last {
        bring(w);
    }
}

/// Most recently active window in `wins`, using a Z-order snapshot with normal windows tiered before topmost overlays.
pub(super) unsafe fn last_active_in(wins: &[HWND], fg: Option<HWND>) -> Option<HWND> {
    let mut v: Vec<HWND> = Vec::new();
    EnumWindows(Some(collect), &mut v as *mut _ as LPARAM);
    let with_topmost: Vec<(HWND, bool)> = v
        .into_iter()
        .filter(|w| wins.contains(w))
        .map(|w| (w, GetWindowLongW(w, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST != 0))
        .collect();
    alt_order::switcher_order(&with_topmost, fg).into_iter().next()
}

/// Handles left-click on a grouped taskbar button when `Opt::GroupClick` is enabled.
/// Returns `true` if handled, or `false` to fall back to the default preview/menu behavior.
pub(crate) unsafe fn click_group(wins: &[HWND]) -> bool {
    let Some(mode) = grouping::GroupClickMode::from_opt(opt(Opt::GroupClick)) else {
        return false;
    };
    let fg = GetForegroundWindow();
    let fg_opt = (!fg.is_null()).then_some(fg);
    let active_fg = fg_opt.filter(|&w| IsIconic(w) == 0);
    let last = last_active_in(wins, fg_opt);
    // Pinned app buttons populate `wins` in EnumWindows Z-order, which shifts after every foreground change;
    // sort a local copy by HWND so Cycle visits every window instead of alternating between the top two.
    let mut ordered: Vec<HWND> = wins.to_vec();
    ordered.sort_unstable_by_key(|&w| w as usize);
    match grouping::group_click_action(mode, &ordered, active_fg, last) {
        None => false,
        Some(grouping::GroupClickAction::Minimize(w)) => {
            minimize(w);
            true
        }
        Some(grouping::GroupClickAction::Focus(w)) => {
            bring(w);
            true
        }
    }
}

pub(crate) fn key_input(vk: u16, flags: u32, tag: usize) -> INPUT {
    let mut i: INPUT = unsafe { zeroed() };
    i.r#type = INPUT_KEYBOARD;
    i.Anonymous.ki.wVk = vk;
    i.Anonymous.ki.dwFlags = flags;
    i.Anonymous.ki.dwExtraInfo = tag;
    i
}

/// Sends an unassigned key tap (`0xE8`) so Windows does not open its own Start menu on `Win` release.
/// Returns `false` when `SendInput` is blocked (e.g. UIPI or kernel anti-cheat while a game is foreground).
pub(crate) unsafe fn tap_e8(tag: usize) -> bool {
    let v = [key_input(0xE8, 0, tag), key_input(0xE8, KEYEVENTF_KEYUP, tag)];
    SendInput(v.len() as u32, v.as_ptr(), size_of::<INPUT>() as i32) == v.len() as u32
}

/// Releases a Win or Alt key with an unassigned 0xE8 tap before it (so no Start menu or window menu bar opens): one
/// SendInput call, so no real key lands in between. false = Windows took nothing or only a part.
pub(crate) unsafe fn masked_release(vk: u16, extended: bool) -> bool {
    let up = KEYEVENTF_KEYUP | if extended { KEYEVENTF_EXTENDEDKEY } else { 0 };
    let v = [key_input(0xE8, 0, 0), key_input(0xE8, KEYEVENTF_KEYUP, 0), key_input(vk, up, 0)];
    SendInput(v.len() as u32, v.as_ptr(), size_of::<INPUT>() as i32) == v.len() as u32
}

