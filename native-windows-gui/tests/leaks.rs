//! Counts live allocations and GDI objects. This is the only test in the file, because other tests would run at the same time.
mod common;

use common::{button, pump, text_input, window};
use native_windows_gui as nwg;
use winapi::um::winnt::HANDLE;
use winapi::um::processthreadsapi::GetCurrentProcess;
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicIsize, Ordering::SeqCst};

struct Counter;

static LIVE: AtomicIsize = AtomicIsize::new(0);

unsafe impl GlobalAlloc for Counter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        LIVE.fetch_add(1, SeqCst);
        System.alloc(layout)
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(1, SeqCst);
        System.dealloc(ptr, layout)
    }
}

#[global_allocator]
static ALLOCATOR: Counter = Counter;

#[link(name = "user32")]
extern "system" {
    fn GetGuiResources(process: HANDLE, flags: u32) -> u32;
}

fn gui_objects() -> (isize, isize) {
    unsafe { (GetGuiResources(GetCurrentProcess(), 0) as isize, GetGuiResources(GetCurrentProcess(), 1) as isize) }
}

/// Fails if the function leaks at least once per 4 calls. Windows and the tables of NWG keep a few objects on their own.
fn check<F: FnMut()>(name: &str, count: isize, mut f: F) {
    for _ in 0..3 {
        f();
    }
    pump();

    let (allocs, (gdi, user)) = (LIVE.load(SeqCst), gui_objects());
    for _ in 0..count {
        f();
    }
    pump();

    let (gdi2, user2) = gui_objects();
    let leaked = [LIVE.load(SeqCst) - allocs, gdi2 - gdi, user2 - user];
    println!("{}: {} calls, allocations {:+}, GDI {:+}, USER {:+}", name, count, leaked[0], leaked[1], leaked[2]);
    assert!(leaked.iter().all(|&n| n < count / 4), "{} leaks: {:?}", name, leaked);
}

#[test]
fn nothing_leaks() {
    let w = window();
    let b = button(&w);
    let png: &[u8] = include_bytes!("../test_rc/splash.png");

    check("set_size", 500, || w.set_size(400, 300));

    check("font", 500, || {
        let mut font = nwg::Font::default();
        nwg::Font::builder().size(17).family("Arial").build(&mut font).unwrap();
    });

    check("font of a control", 100, || {
        let mut font = nwg::Font::default();
        nwg::Font::builder().size(17).family("Arial").build(&mut font).unwrap();
        let mut label = nwg::Label::default();
        nwg::Label::builder().parent(&w).font(Some(&font)).build(&mut label).unwrap();
    });

    check("font families", 20, || { nwg::Font::families(); });

    check("event handler", 500, || {
        let handler = nwg::full_bind_event_handler(&w.handle, |_, _, _| {});
        nwg::unbind_event_handler(&handler);
    });

    check("raw event handler", 500, || {
        let handler = nwg::bind_raw_event_handler(&w.handle, 0x10001, |_, _, _, _| None).unwrap();
        nwg::unbind_raw_event_handler(&handler).unwrap();
    });

    check("controls", 100, || {
        button(&w);
        text_input(&w);
        let mut label = nwg::Label::default();
        nwg::Label::builder().parent(&w).background_color(Some([1, 2, 3])).build(&mut label).unwrap();
    });

    check("window with handler and layouts", 50, || {
        let w = window();
        let (a, b) = (button(&w), button(&w));

        let inner = nwg::FlexboxLayout::default();
        nwg::FlexboxLayout::builder().parent(&w).child(&a).build_partial(&inner).unwrap();
        let outer = nwg::FlexboxLayout::default();
        nwg::FlexboxLayout::builder().parent(&w).child(&b).child_layout(&inner).build(&outer).unwrap();

        nwg::full_bind_event_handler(&w.handle, |_, _, _| {});
    });

    check("file dialog", 30, || {
        let mut dialog = nwg::FileDialog::default();
        nwg::FileDialog::builder()
            .action(nwg::FileDialogAction::Open)
            .filters("Text(*.txt;*.rs)|Any(*.*)")
            .default_folder("C:\\Windows")
            .build(&mut dialog)
            .unwrap();
    });

    check("image", 100, || {
        let mut bitmap = nwg::Bitmap::default();
        nwg::Bitmap::builder().source_bin(Some(png)).size(Some((20, 20))).build(&mut bitmap).unwrap();
        bitmap.copy_as_icon();
    });

    drop(b);
}
