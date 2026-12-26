mod common;

use common::*;
use native_windows_gui as nwg;
use nwg::stretch::{geometry::Size, style::Dimension::Points};
use winapi::um::winuser::*;
use std::cell::{Cell, RefCell};
use std::os::windows::process::CommandExt;
use std::rc::Rc;

/// Collects the names of the events of a window and its children
fn record(window: &nwg::Window) -> Rc<RefCell<Vec<String>>> {
    let events: Rc<RefCell<Vec<String>>> = Default::default();
    let log = events.clone();
    nwg::full_bind_event_handler(&window.handle, move |event, _, _| log.borrow_mut().push(format!("{:?}", event)));
    events
}

fn contains(events: &Rc<RefCell<Vec<String>>>, name: &str) -> bool {
    events.borrow().iter().any(|e| e.starts_with(name))
}

//
// Event handlers
//

#[test]
fn handler_unbinds_itself_while_running() {
    struct Guard(Rc<Cell<bool>>);
    impl Drop for Guard {
        fn drop(&mut self) { self.0.set(true) }
    }

    let w = window();
    let dropped = Rc::new(Cell::new(false));
    let alive_after_unbind = Rc::new(Cell::new(false));
    let slot: Rc<RefCell<Option<nwg::RawEventHandler>>> = Default::default();

    let (guard, slot2, dropped2, alive) = (Guard(dropped.clone()), slot.clone(), dropped.clone(), alive_after_unbind.clone());
    let handler = nwg::bind_raw_event_handler(&w.handle, 0x10002, move |_, msg, _, _| {
        let _keep = &guard;
        if msg == WM_USER + 9 {
            if let Some(handler) = slot2.borrow_mut().take() {
                nwg::unbind_raw_event_handler(&handler).unwrap();
                alive.set(!dropped2.get());
            }
        }
        None
    }).unwrap();

    *slot.borrow_mut() = Some(handler);
    send(&w, WM_USER + 9, 0, 0);

    assert!(alive_after_unbind.get(), "the closure was freed while it was running");
    assert!(dropped.get(), "the closure was never freed");
}

#[test]
fn unbind_after_the_control_is_gone() {
    let w = window();
    let b = button(&w);
    let handler = nwg::full_bind_event_handler(&b.handle, |_, _, _| {});
    drop(b);
    nwg::unbind_event_handler(&handler);
}

#[test]
fn panic_of_a_handler_reaches_the_event_loop() {
    let result = std::thread::spawn(|| {
        let w = window();
        let b = button(&w);
        nwg::full_bind_event_handler(&w.handle, |event, _, _| {
            if let nwg::Event::OnButtonClick = event { panic!("from the handler") }
        });
        post(&b, BM_CLICK, 0, 0);
        nwg::dispatch_thread_events();
    }).join();

    let payload = result.expect_err("the panic was lost");
    assert_eq!(payload.downcast_ref::<&str>(), Some(&"from the handler"));
}

#[test]
fn text_events() {
    let w = window();
    let input = text_input(&w);
    let events = record(&w);

    input.set_text("abc");
    assert!(contains(&events, "OnTextInput"));

    events.borrow_mut().clear();
    post(&input, WM_KEYDOWN, VK_ESCAPE as usize, 0);
    pump();
    assert!(contains(&events, "OnKeyEsc"), "{:?}", events.borrow());

    let mut rich = nwg::RichTextBox::default();
    nwg::RichTextBox::builder().parent(&w).build(&mut rich).unwrap();
    let events = record(&w);
    post(&rich, WM_CHAR, 'x' as usize, 0);
    pump();
    assert!(contains(&events, "OnTextInput"), "{:?}", events.borrow());
}

//
// Layouts
//

#[test]
fn layout_can_change_while_it_moves_controls() {
    let w = window();
    let (a, b) = (button(&w), button(&w));
    let layout = nwg::FlexboxLayout::default();
    nwg::FlexboxLayout::builder().parent(&w).child(&a).child(&b).build(&layout).unwrap();

    let (layout2, b_handle) = (layout.clone(), b.handle);
    nwg::full_bind_event_handler(&a.handle, move |event, _, _| {
        if let nwg::Event::OnResize = event {
            if layout2.has_child(b_handle) {
                layout2.remove_child(b_handle);
            }
        }
    });

    w.set_size(333, 222);
    pump();
    assert!(!layout.has_child(&b));
}

#[test]
fn nested_layouts_keep_their_offset() {
    let w = window();
    let (a, b) = (button(&w), button(&w));

    let inner = nwg::FlexboxLayout::default();
    nwg::FlexboxLayout::builder().parent(&w).child(&b).build_partial(&inner).unwrap();
    let outer = nwg::FlexboxLayout::default();
    nwg::FlexboxLayout::builder().parent(&w)
        .child(&a).child_size(Size { width: Points(150.0), height: Points(100.0) })
        .child_layout(&inner)
        .build(&outer)
        .unwrap();

    let position = b.position();
    assert!(position.0 >= 150, "{:?}", position);

    inner.fit().unwrap();
    assert_eq!(b.position(), position);
}

#[test]
fn grid_layout_fills_the_window() {
    let w = window();
    let (a, b) = (button(&w), button(&w));
    let layout = nwg::GridLayout::default();
    nwg::GridLayout::builder().parent(&w).spacing(0).margin([0, 0, 0, 0]).child(0, 0, &a).child(1, 0, &b).build(&layout).unwrap();

    w.set_size(500, 200);
    pump();
    assert_eq!((a.position(), a.size()), ((0, 0), (250, 200)));
    assert_eq!((b.position(), b.size()), ((250, 0), (250, 200)));
}

//
// Focus
//

#[test]
fn disabled_control_loses_the_focus() {
    let w = window();
    let input = text_input(&w);
    input.set_focus();
    assert!(input.focus());

    input.set_enabled(false);
    assert!(!input.focus());
    assert!(!input.enabled());
}

#[test]
fn window_returns_the_focus_to_its_control() {
    let w = window();
    let _first = text_input(&w);
    let input = text_input(&w);
    input.set_focus();

    // What happens around a modal window
    w.set_enabled(false);
    let modal = window();
    modal.set_focus();
    pump();
    assert!(!input.focus());

    w.set_enabled(true);
    w.set_focus();
    pump();
    assert!(input.focus());
}

//
// Texts and fonts
//

#[test]
fn invalid_text_is_readable() {
    let w = window();
    unsafe { SetWindowTextW(hwnd(&w), [0x41u16, 0xD800, 0x42, 0].as_ptr()); }
    assert_eq!(w.text(), "A\u{FFFD}B");
}

#[test]
fn placeholder_text_has_no_null_characters() {
    let w = window();
    let input = text_input(&w);
    input.set_placeholder_text(Some("Name"));
    assert_eq!(input.placeholder_text(50), "Name");
    assert_eq!(input.placeholder_text(2), "Na");
}

/// Return the space above and below the text of a text input
fn text_margins(input: &nwg::TextInput) -> (i32, i32) {
    use winapi::shared::windef::{POINT, RECT};
    use winapi::um::wingdi::{GetTextMetricsW, SelectObject, TEXTMETRICW};

    unsafe {
        let handle = hwnd(input);
        let (mut window, mut text): (RECT, RECT) = std::mem::zeroed();
        GetWindowRect(handle, &mut window);
        send(input, EM_GETRECT as u32, 0, &mut text as *mut RECT as isize);
        let mut origin = POINT { x: 0, y: text.top };
        ClientToScreen(handle, &mut origin);

        let mut metrics: TEXTMETRICW = std::mem::zeroed();
        let dc = GetDC(handle);
        let old = SelectObject(dc, send(input, WM_GETFONT, 0, 0) as _);
        GetTextMetricsW(dc, &mut metrics);
        SelectObject(dc, old);
        ReleaseDC(handle, dc);

        (origin.y - window.top, window.bottom - origin.y - metrics.tmHeight)
    }
}

/// Print the control and return the colors of a column that has no text
fn column(input: &nwg::TextInput) -> Vec<u32> {
    use winapi::um::wingdi::*;

    let (width, height) = input.size();
    unsafe {
        let screen = GetDC(std::ptr::null_mut());
        let dc = CreateCompatibleDC(screen);
        let bitmap = CreateCompatibleBitmap(screen, width as i32, height as i32);
        let old = SelectObject(dc, bitmap as _);
        send(input, WM_PRINT, dc as usize, (PRF_CLIENT | PRF_NONCLIENT | PRF_ERASEBKGND) as isize);
        let colors = (0..height as i32).map(|y| GetPixel(dc, width as i32 - 10, y)).collect();
        SelectObject(dc, old);
        DeleteObject(bitmap as _);
        DeleteDC(dc);
        ReleaseDC(std::ptr::null_mut(), screen);
        colors
    }
}

#[test]
fn text_is_centered_vertically() {
    let w = window();
    for ex_flags in [0, WS_EX_CLIENTEDGE, WS_EX_STATICEDGE] {
        for font_size in [14, 18, 24] {
            let mut font = nwg::Font::default();
            nwg::Font::builder().size(font_size).family("Segoe UI").build(&mut font).unwrap();
            let mut input = nwg::TextInput::default();
            nwg::TextInput::builder().parent(&w).font(Some(&font)).ex_flags(ex_flags).size((100, 35)).build(&mut input).unwrap();

            for height in [35, 36, 50, 100, 40] {
                input.set_size(100, height);
                assert_eq!(input.size(), (100, height));
                let (above, below) = text_margins(&input);
                assert!(above > 0 && (above - below).abs() <= 1,
                    "ex_flags {:#x}, font {}, height {}: {} above, {} below", ex_flags, font_size, height, above, below);
            }
        }
    }
}

#[test]
fn text_stays_centered_with_another_font() {
    let w = window();
    let input = text_input(&w);
    input.set_size(100, 60);

    let mut font = nwg::Font::default();
    nwg::Font::builder().size(40).family("Segoe UI").build(&mut font).unwrap();
    input.set_font(Some(&font));

    let (above, below) = text_margins(&input);
    assert!(above > 0 && (above - below).abs() <= 1, "{} above, {} below", above, below);
}

#[test]
fn margins_of_text_input_look_like_the_text_area() {
    let w = window();
    let input = text_input(&w);
    input.set_size(100, 40);

    let (frame, white, gray) = unsafe { (GetSysColor(COLOR_WINDOWFRAME), GetSysColor(COLOR_WINDOW), GetSysColor(COLOR_BTNFACE)) };
    let expected = |background| {
        let mut colors = vec![background; 40];
        colors[0] = frame;
        colors[39] = frame;
        colors
    };

    assert_eq!(column(&input), expected(white));
    input.set_readonly(true);
    assert_eq!(column(&input), expected(gray));
    input.set_readonly(false);
    assert_eq!(column(&input), expected(white));
    input.set_enabled(false);
    assert_eq!(column(&input), expected(gray));
}

#[test]
fn margins_of_text_input_can_be_clicked() {
    use winapi::shared::windef::RECT;

    let w = window();
    let input = text_input(&w);
    input.set_size(100, 60);

    let rect = unsafe {
        let mut rect: RECT = std::mem::zeroed();
        GetWindowRect(hwnd(&input), &mut rect);
        rect
    };
    for y in [rect.top + 3, (rect.top + rect.bottom) / 2, rect.bottom - 3] {
        let point = (y as isize) << 16 | ((rect.left + 50) as isize & 0xffff);
        assert_eq!(send(&input, WM_NCHITTEST, 0, point), HTCLIENT as isize);
    }
}

#[test]
fn dropped_font_stays_usable_in_controls() {
    use winapi::um::wingdi::{GetObjectType, OBJ_FONT};

    let w = window();
    let label = {
        let mut font = nwg::Font::default();
        nwg::Font::builder().size(20).family("Arial").build(&mut font).unwrap();
        let mut label = nwg::Label::default();
        nwg::Label::builder().parent(&w).font(Some(&font)).build(&mut label).unwrap();
        label
    };

    let font = label.font().expect("the label has a font");
    assert_eq!(unsafe { GetObjectType(font.handle as _) }, OBJ_FONT);
}

//
// Controls
//

#[test]
fn list_view_columns() {
    let w = window();
    let mut list = nwg::ListView::default();
    nwg::ListView::builder()
        .parent(&w)
        .list_style(nwg::ListViewStyle::Detailed)
        .ex_flags(nwg::ListViewExFlags::CHECK_BOXES)
        .build(&mut list)
        .unwrap();

    assert_eq!(list.column_len(), 0);
    for (name, width) in &[("A", 70), ("B", 90)] {
        list.insert_column(nwg::InsertListViewColumn { text: Some(name.to_string()), width: Some(*width), ..Default::default() });
    }
    assert_eq!(list.column_len(), 2);
    assert_eq!((list.column_width_at(0), list.column_width_at(1)), (70, 90));

    list.insert_items_row(None, &["1", "2"]);
    assert!(!list.row_checked(0));
    list.set_row_checked(0, true);
    assert!(list.row_checked(0));
    assert_eq!(list.item(0, 1, 10).map(|i| i.text), Some("2".to_string()));
}

#[test]
fn tray_notification_with_long_texts() {
    let w = window();
    let icon = nwg::Icon::from_system(nwg::OemIcon::Information);
    let long = "\u{1F980}".repeat(300);
    let mut tray = nwg::TrayNotification::default();
    nwg::TrayNotification::builder()
        .parent(&w).icon(Some(&icon)).tip(Some(&long)).info(Some(&long)).info_title(Some(&long))
        .build(&mut tray)
        .unwrap();
    tray.show(&long, Some(&long), None, None);
}

//
// Resources
//

#[test]
fn file_dialog_in_a_thread_without_init() {
    std::thread::spawn(|| {
        let mut dialog = nwg::FileDialog::default();
        nwg::FileDialog::builder()
            .title("Test")
            .action(nwg::FileDialogAction::Open)
            .multiselect(true)
            .filters("Text(*.txt)|Any(*.*)")
            .build(&mut dialog)
            .unwrap();
        assert!(dialog.multiselect());
        assert!(dialog.set_filters("no parentheses").is_err());
        assert!(dialog.set_default_folder("C:\\does\\not\\exist").is_err());
    }).join().unwrap();
}

#[test]
fn file_dialog_that_was_not_built() {
    let dialog = nwg::FileDialog::default();
    assert!(!dialog.multiselect());
    assert!(dialog.get_selected_item().is_err());
    assert!(dialog.get_selected_items().is_err());
    assert!(dialog.set_multiselect(true).is_err());
}

#[test]
fn clipboard() {
    let w = window();
    nwg::Clipboard::try_set_data_text(&w, "Grüße \u{1F980}").unwrap();
    assert_eq!(nwg::Clipboard::data_text(&w).as_deref(), Some("Grüße \u{1F980}"));

    nwg::Clipboard::set_data_text(&w, "");
    assert_eq!(nwg::Clipboard::data_text(&w).as_deref(), Some(""));

    // Held by another window of another thread
    let (ready, wait_ready) = std::sync::mpsc::channel();
    let (done, wait_done) = std::sync::mpsc::channel::<()>();
    let holder = std::thread::spawn(move || {
        let w = window();
        nwg::Clipboard::try_open(&w).unwrap();
        ready.send(()).unwrap();
        wait_done.recv().unwrap();
        nwg::Clipboard::close();
    });
    wait_ready.recv().unwrap();
    assert!(nwg::Clipboard::try_set_data_text(&w, "x").is_err());
    assert_eq!(nwg::Clipboard::data_text(&w), None);
    done.send(()).unwrap();
    holder.join().unwrap();

    nwg::Clipboard::clear();
    assert_eq!(nwg::Clipboard::data_text(&w), None);
}

#[test]
fn locale() {
    let us = nwg::Locale::from_str("en-US").unwrap();
    assert!(matches!(us.calendar(), nwg::Calendar::Gregorian));
    us.calendar2(); // Depends on the version of Windows
    assert!(matches!(us.first_day_of_week(), 6));

    let german = nwg::Locale::from_str("de-DE").unwrap();
    assert!(matches!(german.negative_currency_mode(), nwg::NegativeCurrency::Mode8));
    assert_eq!(german.native_display_name(), "Deutsch (Deutschland)");
    assert_eq!(german.english_display_name(), "German (Germany)");
}

#[test]
fn plotters_without_a_display() {
    let w = window();
    let mut canvas = nwg::Plotters::default();
    // Direct2D is not available in every session. An error is fine, a crash is not.
    if nwg::Plotters::builder().parent(&w).build(&mut canvas).is_ok() {
        canvas.draw().unwrap();
    }
}

//
// Common controls
//

/// The version of the common controls is chosen once per process, so this runs in its own process
#[test]
fn visual_styles_are_enabled() {
    const CHILD: &str = "NWG_TEST_COMCTL32";

    if std::env::var_os(CHILD).is_none() {
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args(&["--exact", "visual_styles_are_enabled"])
            .env(CHILD, "1")
            .creation_flags(0x08000000)
            .status()
            .unwrap();
        assert!(status.success());
        return;
    }

    nwg::enable_visual_styles();
    let _w = window();

    // DLLVERSIONINFO: size, major version, minor version, build number, platform
    let mut version = [20u32, 0, 0, 0, 0];
    unsafe {
        use winapi::um::libloaderapi::{LoadLibraryW, GetProcAddress};
        let name: Vec<u16> = "comctl32.dll\0".encode_utf16().collect();
        let function = GetProcAddress(LoadLibraryW(name.as_ptr()), b"DllGetVersion\0".as_ptr() as _);
        assert!(!function.is_null());
        let get_version: unsafe extern "system" fn(*mut [u32; 5]) -> i32 = std::mem::transmute(function);
        get_version(&mut version);
    }
    assert_eq!(version[1], 6);
}
