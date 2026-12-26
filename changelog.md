1.1.0 (fork: https://github.com/staticlibs/native-windows-gui)

Fixes
* The library builds again from a fresh checkout, and starts in executables without a manifest
* Event handlers are freed when their window is destroyed, and can be unbound while they are running
* Layouts can be used by the event handlers of the controls that they move. Fix nested layouts and layouts with high-dpi
* A panic in an event handler is raised again by `dispatch_thread_events` and does not abort the process
* `OnKeyEsc` is raised in text boxes, `OnTextInput` in `RichTextBox`
* Common controls 6 are always loaded by `enable_visual_styles`. `ListView::insert_column` does not hang with the older version
* Delete fonts, release screen device contexts, file dialogs, images and the bitmap of `Plotters`
* `FileDialog` works in threads that did not call `init`. Using a dialog that was not built does not read a null pointer
* `Clipboard` waits for other applications and does not panic if the clipboard is busy
* Fix `Locale::negative_currency_mode`, `native_display_name`, `calendar2` and undefined behaviour in number values
* Texts with invalid characters are readable, instead of "Decoding error"
* Tray notifications with long titles do not panic
* Windows return the keyboard focus to their last control when they are activated
* `set_enabled` uses `EnableWindow`, so disabled controls lose the focus
* Lists of `ComboBox` have a scroll bar
* System images are not destroyed
* Fix a crash in `Plotters` when Direct2D is not available
* Text of `TextInput` is centered vertically, also after `set_font`. The margins have the color of the control and can be clicked
* `TextInput::size` returns the size that was set, not the one of the client area

Added
* `Clipboard::try_open`, `try_set_data_text`, `owner`, `ClipboardData::len`
* `ListViewExFlags::CHECK_BOXES`, `ListViewFlags::AUTO_ARRANGE`, `ListView::row_checked`, `set_row_checked`, `column_width_at`
* `Font::from_handle`, `RawResource::as_slice`
* `FlexboxLayoutChild` is public

Changed
* `Font` owns its system font and has a private field: use `Font::from_handle` to wrap a handle
* `RawResource::as_mut_slice` takes `&mut self`
* `Clipboard::clear` has no type parameter
* `Font::add_memory_font` takes a `&[u8]`
* The minimum version of Rust is 1.70

1.0.13
* Released on crates.io from the last commit of the original repository

1.0.12
* A new plotting control
* Added support for system key events  (thanks to dnlmlr)
* Replace target_arch with target_pointer_width (thanks to skyfloogle)
* Minor improvements in the rich label control
* Fix window centering with high dpi enabled
* New release for native-windows-derive (1.0.4)
  * Support for generics in native-windows-derive (thanks to RicoRodriges)
  * Fix deriving partial into into other partials (thanks to yakov-bakhmatov)

1.0.11
* Double buffer option for ListView
* Fix a treeview issue when building without the image-list feature
* FIx dpi awareness with min/max functions
* Deprecate `Timer`
* Added `AnimationTimer`, a all around better timer component
* Fix some resource leak
* Added support for `raw-window-handle` ini Window and ExternCanvas
* Fixed to panics warnings on rust 1.51.0

1.0.10
* Fixed a compiling bug when using `no-default-features`

1.0.9
* BREAKING CHANGE: File dialog `get_selected_item` & `get_selected_items` now return `OsString` instead of String to handle some exotic Windows path
* Added vertical alignment  `v_align` to label (defaults to center)
* Added vertical alignment `v_align` to combobox (defaults to center)
* Fixed multi-line label alignment 
* Added helpers functions to Bitmap and Icons
* Added the `Monitor` struct to query monitor and screen information
* Added `center` to the window builder to center a window on screen
* Fixed the text input refresh after calling `set_password_char`
* `maximise`, `minimise`, `restore` for window control

1.0.8

* Added `Menu::popup_with_flags` to customize the display of popup menus
* Added a way to specify the extended window flags to all controls
* Added a new layout type `Dynamic Layout` (thanks to RicoRodriges)
* Added a way to directly set the column width in a data grid view (thanks to RicoRodriges)
* Some grammar and spelling fix (thanks to bingen13 and celialewis3)
* Fix the derive macro so that it works with the rust 2018 module aliasing (native-windows-derive v 1.0.3)

1.0.7

* Fixed support for the GNU toolchain

1.0.6

* Added rich textbox feature
* Added rich label control (a label using tich text box under the hood)
* Fixed the headers of the list view and few other rendering bug (thanks to RicoRodriges)
* New list view events (thanks to RicoRodriges)
* Fixed a severe memory leak in image creation (thanks to RicoRodriges)
* Fix a z order bug with the tab naviguation
* Added `selected_item_count` and `selected_items` to Treeview.
* Fixed `selected_item` in TreeView to support item set programatically

1.0.5

* Added placeholder for textinput
* Fixed a crasher when resizing a tab container
* Icon can now be loaded from memory
* Bitmap can be converted to icons using `Bitmap::copy_as_icon`
* Systray pop up menu now closes when you click outside of them
* Embedded image loading functions (`EmbedResource::image`, `EmbedResource::icon`, etc) have a new `size` parameter
* 2 new events for menus
  * OnMenuEnter: Raised when a menu is shown on screen
  * OnMenuExit: Raised when a menu is closed by the user. Either by selecting an item or by clicking outside of it.

1.0.4

* Documentation fixes
* Get parent item in tree view
* Load any image from embed source
* Set/Get listview background color
* always show selected items in listview and treeview (even if the control does not have focus)

1.0.3

* A few bug fixes
* Add the ability to move controls in a grid layout
* Added the `OnMinMaxInfo` event to handle the min/max size of a window
* Fixed the tab header height

1.0.2

* Fix carriage return in multiline textbox. 100% sure it was working but heh
* Clipboard internal APi improvement by @DoumanAsh
* Update some progress bar flags at runtime with `add_flags` and `remove_flags` 
* Modal message boxes

1.0.1

* A quickfix for the docs.rs documentation.

1.0.0

* Initial release