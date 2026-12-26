use winrt_notification::Toast;

/// Registered Windows AppUserModelID matching the Start Menu shortcut created by Inno Setup.
pub const APP_USER_MODEL_ID: &str = "RustLeech.App";

/// Send a non-blocking Windows toast notification.
pub fn send_system_notification(title: String, body: String) {
    std::thread::spawn(move || {
        let _ = Toast::new(APP_USER_MODEL_ID)
            .title(&title)
            .text1(&body)
            .show();
    });
}
