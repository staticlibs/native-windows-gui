#![allow(dead_code)]
use native_windows_gui as nwg;
use winapi::shared::minwindef::{LPARAM, WPARAM};
use winapi::shared::windef::HWND;
use winapi::um::winuser::*;
use std::{mem, ptr};

/// Process the messages in the queue of the thread like `dispatch_thread_events`, without waiting for new ones
pub fn pump() {
    unsafe {
        let mut msg: MSG = mem::zeroed();
        while PeekMessageW(&mut msg, ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
            if IsDialogMessageW(GetAncestor(msg.hwnd, GA_ROOT), &mut msg) == 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }
}

pub fn window() -> nwg::Window {
    nwg::init().unwrap();
    // `init` does not do it with the feature `no-styling`. A build of the whole workspace has it, because an example uses it.
    nwg::enable_visual_styles();

    let mut window = nwg::Window::default();
    nwg::Window::builder()
        .flags(nwg::WindowFlags::WINDOW | nwg::WindowFlags::VISIBLE)
        .size((400, 300))
        .title("NWG test")
        .build(&mut window)
        .unwrap();

    pump();
    window
}

pub fn button(parent: &nwg::Window) -> nwg::Button {
    let mut button = nwg::Button::default();
    nwg::Button::builder().parent(parent).build(&mut button).unwrap();
    button
}

pub fn text_input(parent: &nwg::Window) -> nwg::TextInput {
    let mut input = nwg::TextInput::default();
    nwg::TextInput::builder().parent(parent).build(&mut input).unwrap();
    input
}

pub fn hwnd<C: Into<nwg::ControlHandle>>(control: C) -> HWND {
    control.into().hwnd().unwrap()
}

pub fn send<C: Into<nwg::ControlHandle>>(control: C, msg: u32, w: WPARAM, l: LPARAM) -> isize {
    unsafe { SendMessageW(hwnd(control), msg, w, l) }
}

pub fn post<C: Into<nwg::ControlHandle>>(control: C, msg: u32, w: WPARAM, l: LPARAM) {
    unsafe { PostMessageW(hwnd(control), msg, w, l); }
}
