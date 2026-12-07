//! A Windows Help viewer for books supplied by Bevel95 programs over their private pipe.
//! The executable has no built-in program catalog.
#![windows_subsystem = "windows"]

mod actions;
mod dialogs;
mod manual;
mod print;

use std::io::{self, Read};
use std::ptr::null_mut;
use std::sync::mpsc;

use bevel_core::help::{Catalog, wire};
use bevel_core::html_help::{HtmlHelp, Part, Tab};
use bevel_core::kit::Form;
use bevel_core::theme::Era;
use bevel_winkit::help::Target;
use bevel_winkit::kit::{self, Hosted, Kind, Look};
use bevel_winkit::log::log;
use bevel_winkit::look;
use bevel_winkit::util::wide;
use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromWindow,
};
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, EnumThreadWindows, GUITHREADINFO, GetGUIThreadInfo, GetLastActivePopup, GetMessageW, GetWindowThreadProcessId, IsIconic, IsZoomed, MSG, PostMessageW, PostThreadMessageW,
    SW_MINIMIZE, SW_RESTORE, SetForegroundWindow, SetWindowTextW, ShowWindow, TranslateMessage, WM_CLOSE, WM_NULL,
};

#[derive(Clone, Copy)]
struct Caller {
    era: Era,
    scale: i32,
    owner: HWND,
    process: u32,
}

impl Caller {
    fn parse(args: Vec<String>) -> Option<(Self, Target)> {
        let mut args = args.into_iter();
        let mut era = None;
        let mut scale = None;
        let mut target = None;
        let mut owner = None;
        let mut process = None;
        let mut pipe = false;
        while let Some(key) = args.next() {
            match key.as_str() {
                "--pipe" => pipe = true,
                "--era" => {
                    era = Some(match args.next()?.as_str() {
                        "95" | "98" | "2000" => Era::Win2000,
                        _ => return None,
                    })
                }
                "--scale" => scale = args.next()?.parse::<i32>().ok().filter(|s| (1..=8).contains(s)),
                "--open" => target = Target::parse(&args.next()?),
                "--owner" => owner = Some(args.next()?.parse::<usize>().ok()? as HWND),
                "--parent" => process = args.next()?.parse().ok(),
                _ => return None,
            }
        }
        if !pipe {
            return None;
        }
        Some((Self { era: era?, scale: scale?, owner: owner?, process: process? }, target?))
    }

    fn live(&self) -> bool {
        if self.owner.is_null() {
            return true;
        }
        let mut pid = 0;
        // SAFETY: Windows validates the handle; the output is one live DWORD.
        unsafe { GetWindowThreadProcessId(self.owner, &mut pid) != 0 && pid == self.process }
    }
}

fn monitor_info(hwnd: HWND) -> MONITORINFO {
    let fallback = if hwnd.is_null() { MONITOR_DEFAULTTOPRIMARY } else { MONITOR_DEFAULTTONEAREST };
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    // SAFETY: Windows selects a monitor for the window (or the primary for an independent viewer).
    if unsafe { GetMonitorInfoW(MonitorFromWindow(hwnd, fallback), &mut info) } == 0 {
        let work = look::main_screen().0;
        info.rcMonitor = work;
        info.rcWork = work;
    }
    info
}

// Both games define their WinHelp article window in 1024ths of the screen.
// Perform WinHelp's integer arithmetic at the logical resolution before upscaling.


fn on_screen(work: RECT, pos: (i32, i32), width: i32, height: i32) -> (i32, i32) {
    (pos.0.min(work.right - width).max(work.left), pos.1.min(work.bottom - height).max(work.top))
}

fn minimize<H: Hosted>() {
    if let Some(hwnd) = kit::hwnd::<H>() {
        // SAFETY: this is our open program window.
        unsafe { ShowWindow(hwnd, SW_MINIMIZE) };
    }
}

fn bring_forward(hwnd: HWND) {
    // SAFETY: a current viewer window. Restore only when minimized.
    unsafe {
        if IsIconic(hwnd) != 0 {
            ShowWindow(hwnd, SW_RESTORE);
        }
        let active = if IsWindowEnabled(hwnd) == 0 { GetLastActivePopup(hwnd) } else { hwnd };
        SetForegroundWindow(active);
    }
}

struct Modern {
    form: HtmlHelp,
    era: Era,
    using_help: bool,
}

impl Hosted for Modern {
    type F = HtmlHelp;
    fn form(&self) -> &HtmlHelp {
        &self.form
    }
    fn form_mut(&mut self) -> &mut HtmlHelp {
        &mut self.form
    }

    fn activate(part: Part) {
        match part {
            Part::Close => kit::close::<Self>(),
            Part::Minimize => minimize::<Self>(),
            Part::Maximize => kit::toggle_maximize::<Self>(),
            Part::InternetOptions => actions::internet_options(),
            Part::Print => {
                if let Some(hwnd) = kit::hwnd::<Self>() {
                    dialogs::print(hwnd);
                }
            }
            Part::Find => {
                if let Some(hwnd) = kit::hwnd::<Self>() {
                    dialogs::find(hwnd);
                }
            }
            Part::TopicsFound => {
                if let Some(hwnd) = kit::hwnd::<Self>() {
                    dialogs::topics_found(hwnd);
                }
            }
            Part::Copy => {
                if let Some(hwnd) = kit::hwnd::<Self>()
                    && let Some(text) = kit::with::<Self, _>(|h| h.form.copy_text())
                {
                    actions::copy(hwnd, &text);
                }
            }
            Part::WindowMenu => {
                if let (Some(hwnd), Some(look), Some(era)) =
                    (kit::hwnd::<Self>(), kit::look_of::<Self>(), kit::with::<Self, _>(|h| h.era))
                {
                    actions::window_menu(hwnd, &look, era);
                }
            }
            _ => {
                let mut resize = false;
                kit::update::<Self>(|h| {
                    let before = h.form.size();
                    h.form.activate(part);
                    resize = before != h.form.size();
                });
                if resize && let Some(look) = kit::look_of::<Self>() {
                    // Folding the navigation pane keeps the right edge of the article still.
                    kit::retheme_with::<Self>(look, |w, _, now| (now.right - w, now.top));
                }
            }
        }
    }

    fn resized(&mut self, size: (i32, i32), maximized: bool) {
        self.form.set_size(size);
        self.form.set_maximized(maximized);
    }

    fn minimum_size(&self) -> (i32, i32) {
        (215, 200)
    }
    fn closing(&mut self, _hwnd: HWND) {
        dialogs::close();
    }
}

fn show(caller: Caller, look: &Look, book: &Catalog, target: Target) -> Option<HWND> {
    if !caller.live() || matches!(target, Target::Topic(i) if i >= book.topics.len()) {
        return None;
    }
    let manual;
    let book = if target == Target::UsingHelp {
        manual = manual::using_help();
        &manual
    } else {
        book
    };

    let tab = match target {
        Target::Index => Tab::Index,
        Target::Search => Tab::Search,
        _ => Tab::Contents,
    };
    let using_help = target == Target::UsingHelp;
    if let Some(hwnd) = kit::hwnd::<Modern>()
        && kit::with::<Modern, _>(|h| h.using_help == using_help) == Some(true)
    {
        let mut resize = false;
        kit::update::<Modern>(|h| {
            let before = h.form.size();
            match target {
                Target::Topic(i) => {
                    h.form.show_topic(i);
                }
                Target::UsingHelp => {
                    h.form.show_tab(tab);
                    h.form.show_topic(book.home);
                }
                _ => h.form.show_tab(tab),
            }
            resize = h.form.size() != before;
        });
        if resize {
            kit::retheme_with::<Modern>(look.clone(), |w, _, now| (now.right - w, now.top));
        }
        bring_forward(hwnd);
        return Some(hwnd);
    }
    let mut form = HtmlHelp::new(caller.era, book.clone(), tab);
    if let Target::Topic(i) = target {
        form.show_topic(i);
    }
    if let Some(hwnd) = kit::hwnd::<Modern>() {
        dialogs::close();
        let title = wide(form.title());
        kit::update::<Modern>(|h| {
            form.set_size(h.form.size());
            // SAFETY: the viewer's own window.
            form.set_maximized(unsafe { IsZoomed(hwnd) } != 0);
            h.form = form;
            h.using_help = using_help;
        });
        // SAFETY: this is our live window, and the title includes a terminating NUL.
        unsafe { SetWindowTextW(hwnd, title.as_ptr()) };
        bring_forward(hwnd);
        return Some(hwnd);
    }
    let work = monitor_info(caller.owner).rcWork;
    let (x, y) = (230, 30);
    let kind = Kind::ResizableProgram { small: Some(HtmlHelp::icon(caller.era)), big: None };
    kit::open_as(kind, Modern { form, era: caller.era, using_help }, look.clone(), |w, h| {
        on_screen(work, (work.left + x * caller.scale, work.top + y * caller.scale), w, h)
    })
}

fn run(caller: Caller, book: Catalog, target: Target) -> Result<(), String> {
    let look = look::for_era(caller.era, caller.scale)?;
    show(caller, &look, &book, target).ok_or("the requested Help window could not open")?;

    // Keep the GUI thread free for Win32, including the native printer dialog. The channel
    // retains requests if Print runs a nested message loop and consumes the wakeup message.
    let (tx, rx) = mpsc::channel();
    // SAFETY: the current GUI thread has a message queue after its first window was created.
    let thread = unsafe { GetCurrentThreadId() };
    std::thread::spawn(move || {
        let mut stream = io::stdin().lock();
        loop {
            let mut command = [0; 4];
            let target = stream.read_exact(&mut command).ok().map(|()| Target::from_code(u32::from_le_bytes(command)));
            if tx.send(target).is_err() {
                break;
            }
            if target.is_some() {
                // If native Print is modal, bring that dialog forward now. The requested
                // topic is still queued for the main message loop when printing finishes.
                let mut gui = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
                // SAFETY: only foreground windows belonging to this viewer's GUI thread.
                unsafe {
                    if GetGUIThreadInfo(thread, &mut gui) != 0
                        && !gui.hwndActive.is_null()
                        && GetWindowThreadProcessId(gui.hwndActive, null_mut()) == thread
                    {
                        SetForegroundWindow(gui.hwndActive);
                    }
                }
            }
            // SAFETY: wake our own GUI thread so it can consume the channel without polling.
            unsafe { PostThreadMessageW(thread, WM_NULL, 0, 0) };
            if target.is_none() {
                // A system Print dialog can be running its own modal loop. Close the Help
                // thread's windows as well so it releases the printer and any disabled owner.
                unsafe extern "system" fn close_window(hwnd: HWND, _: isize) -> i32 {
                    // SAFETY: EnumThreadWindows supplied a window on this viewer's GUI thread.
                    unsafe { PostMessageW(hwnd, WM_CLOSE, 0, 0) };
                    1
                }
                // SAFETY: enumeration is confined to this viewer's own GUI thread.
                unsafe { EnumThreadWindows(thread, Some(close_window), 0) };
                break;
            }
        }
    });

    let mut msg = MSG::default();
    'windows: while kit::hwnd::<Modern>().is_some() {
        for target in rx.try_iter() {
            match target {
                Some(request) if caller.live() => {
                    show(caller, &look, &book, request);
                }
                _ => break 'windows,
            }
        }
        // SAFETY: standard message pump on the owner thread, no borrowed viewer state.
        unsafe {
            if GetMessageW(&mut msg, null_mut(), 0, 0) <= 0 {
                break;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    dialogs::close();
    kit::close::<Modern>();
    Ok(())
}

fn main() {
    // Where this run keeps its data, decided once, before anything is read or logged.
    let Some(args) = bevel_winkit::log::program_start() else { return };
    // Never Bevel95's own folder as the working folder (decisions.md, "Folder windows").
    bevel_winkit::shell::start_in_profile();
    bevel_winkit::log::started();
    // A panic on a worker thread closes the windows: none is left looking alive (decisions.md).
    bevel_winkit::panic::install(bevel_winkit::panic::close_windows_after);
    // A double-click carries no book and should not wait for a pipe that will never arrive.
    let Some((caller, target)) = Caller::parse(args) else { return };
    look::dpi_aware();
    let book = match wire::read(&mut io::stdin().lock()) {
        Ok(book) => book,
        Err(error) => {
            log(&format!("Windows Help could not read its book: {error}"));
            return;
        }
    };
    if let Err(error) = run(caller, book, target) {
        log(&format!("Windows Help: {error}"));
    }
}

#[cfg(test)]
mod tests {
    

}
