#![windows_subsystem = "windows"]

fn main() {
    // Keep the MTA alive between control centre requests. Releasing the last
    // apartment can unload the WinRT factory cached by windows-rs.
    let _dock_mta = std::env::args_os().nth(1)
        .filter(|a| a == "--dock" || a == "--shell")
        .and_then(|_| unsafe { windows::Win32::System::Com::CoIncrementMTAUsage() }.ok());
    rf_app::main();
    if let Some(cookie) = _dock_mta {
        let _ = unsafe { windows::Win32::System::Com::CoDecrementMTAUsage(cookie) };
    }
    rf_app::end_after_pdf(0);
}
