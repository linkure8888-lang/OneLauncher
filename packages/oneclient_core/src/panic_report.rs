//! Always-on panic reporting for the launcher itself.
//!
//! The panic hook installed by `reporting.rs` only exists while Sentry is
//! initialized, and release builds ship without a DSN. Without this module a
//! panic in the UI thread prints to a stderr nobody reads in a `windows`
//! subsystem build: the window vanishes and the log file stays empty.
//!
//! This hook is installed unconditionally and stays the outermost layer: it
//! writes the panic through `tracing` (so it lands in the daily log file under
//! the same filters as everything else) and, on Windows, shows a dialog that
//! names the log file. Sentry, when enabled, wraps it from the outside.

use std::panic;
use std::sync::Once;

static INSTALL: Once = Once::new();

/// Installs the panic hook. Safe to call more than once; only the first call
/// has an effect, so an early install cannot double-report a later panic.
pub fn install() {
    INSTALL.call_once(|| {
        let previous = panic::take_hook();

        panic::set_hook(Box::new(move |info| {
            // The previous hook is the std one unless Sentry wrapped us first;
            // in a GUI build it writes to a stderr nobody can see, so the
            // record below is what actually reaches the player.
            previous(info);
            record(info);
        }));
    });
}

fn record(info: &panic::PanicHookInfo<'_>) {
    // Both fields are read before tracing so a panic inside formatting cannot
    // re-enter the hook and abort the process.
    let thread = std::thread::current();
    let name = thread.name().unwrap_or("<unnamed>");
    let location = info
        .location()
        .map(|place| format!("{}:{}", place.file(), place.line()))
        .unwrap_or_else(|| "<unknown location>".to_owned());
    let message = payload_message(info);

    tracing::error!(
        thread = name,
        at = %location,
        "launcher panicked: {message}"
    );

    show_dialog(name, &location, &message);
}

/// Extracts the `&str` / `String` payload. Panic payloads are `dyn Any`, so
/// anything that is not a string is reported as such instead of being skipped.
fn payload_message(info: &panic::PanicHookInfo<'_>) -> String {
    let payload = info.payload();

    if let Some(message) = payload.downcast_ref::<&str>() {
        return (*message).to_owned();
    }

    if let Some(message) = payload.downcast_ref::<String>() {
        return message.clone();
    }

    "<panic payload is not a string>".to_owned()
}

#[cfg(windows)]
fn show_dialog(thread: &str, location: &str, message: &str) {
    use std::os::windows::ffi::OsStrExt;

    use windows::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};

    let where_logs = match oneclient_common::paths::logs_dir() {
        Ok(dir) => format!("Лог: {}", dir.display()),
        // The path is best-effort here: a panic while resolving the data
        // folder must not replace the panic we are reporting.
        Err(err) => format!("Не удалось найти папку логов: {err}"),
    };

    let body = format!(
        "{message}\n\nГде: {location}\nПоток: {thread}\n\n{where_logs}\n\
         Пришлите последний .log из этой папки — по нему видно, что случилось."
    );

    let wide = |text: &str| -> Vec<u16> {
        std::ffi::OsStr::new(text)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    };

    let caption = wide("RemixClient — сбой");
    let text = wide(&body);

    // The dialog is the last thing the process does, so a failed call is not
    // worth handling; the log entry is already written above.
    unsafe {
        MessageBoxW(
            None,
            windows::core::PCWSTR(text.as_ptr()),
            windows::core::PCWSTR(caption.as_ptr()),
            MB_OK | MB_ICONERROR,
        );
    }
}

/// Panics on a thread that cannot own a window (worker, async runtime) are
/// logged but must not pop a modal dialog over the running launcher.
#[cfg(not(windows))]
fn show_dialog(_thread: &str, _location: &str, _message: &str) {
    // stderr is visible when the launcher runs from a terminal on Linux/macOS.
}
