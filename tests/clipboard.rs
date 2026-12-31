//! What is on the clipboard for an app that asks for text first. These tests write to the clipboard of
//! whoever runs them, so they are ignored by default and CI runs them on its own machine:
//! `cargo test --test clipboard -- --ignored`. A window station of the test's own would keep them off
//! a person's clipboard, but Windows refuses `OpenClipboard` there.

#![cfg(windows)]

use std::path::PathBuf;
use std::ptr::{null, null_mut};

use clippath::capture::{self, Captured, Text};
use clippath::win::{self, Clipboard, wide};
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, HWND_MESSAGE, RegisterClassW, WNDCLASSW,
};

/// A window that renders nothing, as the watcher does for an app that takes no path.
fn window() -> HWND {
    unsafe {
        let class = wide("clippath-clipboard-test");
        let instance = GetModuleHandleW(null());
        let definition = WNDCLASSW {
            lpfnWndProc: Some(DefWindowProcW),
            hInstance: instance,
            lpszClassName: class.as_ptr(),
            ..std::mem::zeroed()
        };
        RegisterClassW(&definition);
        let hwnd = CreateWindowExW(
            0, class.as_ptr(), null(), 0, 0, 0, 0, 0, HWND_MESSAGE, null_mut(), instance, null(),
        );
        assert!(!hwnd.is_null(), "no window: {}", std::io::Error::last_os_error());
        hwnd
    }
}

/// What an app that asks for text first gets: whether text is announced, and the text.
fn text_first(reader: HWND) -> (bool, Option<String>) {
    let announced = win::has_format(win::UNICODE_TEXT);
    let clip = Clipboard::open(reader).unwrap();
    let text = clip.get(win::UNICODE_TEXT).map(|bytes| {
        let units: Vec<u16> = bytes.as_chunks::<2>().0.iter().map(|b| u16::from_le_bytes(*b)).collect();
        String::from_utf16_lossy(&units).trim_end_matches('\0').to_owned()
    });
    (announced, text)
}

#[test]
#[ignore = "writes to the clipboard: for CI"]
fn text_is_announced_only_when_asked_for_and_another_copy_stays() {
    let (watcher, reader) = (window(), window());
    let image = Captured { path: PathBuf::new(), out: "\"C:\\x.png\"".into(), png: vec![1; 8], dib: Some(vec![2; 8]) };
    capture::offer(&Clipboard::open(watcher).unwrap(), &image, Text::Delayed, true).unwrap();

    // the fault: text is announced, and an app that takes no path is given none
    assert_eq!(text_first(reader), (true, None));
    assert!(win::has_format(win::DIB));

    capture::offer_again(watcher, &image, false, false).unwrap();
    assert_eq!(text_first(reader), (false, None));
    assert!(win::has_format(win::DIB) && win::has_format(win::register_format("PNG")));
    assert!(win::has_format(win::register_format("CanIncludeInClipboardHistory")));

    capture::offer_again(watcher, &image, true, false).unwrap();
    assert!(win::has_format(win::UNICODE_TEXT));

    let theirs = Clipboard::open(reader).unwrap();
    theirs.empty().unwrap();
    theirs.put_text("theirs").unwrap();
    drop(theirs);
    capture::offer_again(watcher, &image, false, true).unwrap();
    assert_eq!(text_first(watcher), (true, Some("theirs".into())));
}
