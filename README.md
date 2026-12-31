# RustyFiles Optimized · Windows x64

Unofficial customization of [RustyFiles 1.3.5 by Özer Güzel](https://github.com/gelenmedya/rustyfiles/tree/v1.3.5). [MIT](LICENSE) · [Third-party notices](THIRD-PARTY-NOTICES.md) · [Original documentation](UPSTREAM.md)

**Source release.** Optimized refers to the switching workflow. No CPU, memory or speed benchmarks are available. Downloads in the original documentation install the upstream edition.

## Install from source

Install Git, [Rust 1.100+](https://rustup.rs/) (MSVC x64) and Visual Studio Build Tools with **Desktop development with C++** and the Windows SDK. Close RustyFiles first and back up existing settings. This build shares the upstream app name and settings. Open a new PowerShell window.

~~~powershell
git clone --depth 1 --branch optimized https://github.com/emadshokry/rustyfiles-optimized.git
cd rustyfiles-optimized
.\scripts\install.ps1
~~~

The script builds in release mode and installs for your user. Keep the folder. To try the file manager without installing, replace the last line with `cargo run --release -p rf-app --bin rustyfiles`. To uninstall, run `.\scripts\install.ps1 -Uninstall` from the same folder. Upstream updates may replace custom changes.

## Dock and gestures

Start the RustyFiles dock (the executable accepts **--dock**). Open Control Centre to toggle Mobile Hotspot on supported Windows hardware. This fork also adjusts Alt+Tab handling for the Glass switcher.

In Windows Settings → Bluetooth & devices → Touchpad → Advanced gestures, select a custom shortcut for each three-finger swipe. Record the keys below. Test the keyboard combinations first. They are global while the dock is running and can conflict with other tools.

| Swipe | Shortcut | Action |
| --- | --- | --- |
| Left | Ctrl+Shift+F10 | Previous window |
| Right | Ctrl+Shift+F9 | Next window |
| Up | Ctrl+Shift+F11 | Keep Glass open for selection |
| Down | Ctrl+Shift+F8 | Cancel Glass if open, otherwise toggle desktop |

Horizontal swipes commit after 800 ms without another step. Physical up/down gestures still need hardware verification. Restore the previous gestures in Windows Settings if you uninstall.

## التثبيت بالعربي

النسخة دي بتضيف زر الهوت سبوت وبتعدّل التنقل بين الشبابيك. نزّل Git وRust وأدوات Visual Studio المذكورة فوق، واقفل البرنامج وخد نسخة من إعداداتك. افتح PowerShell جديد ونفّذ الأوامر التلاتة بالترتيب. أول مرة هتاخد وقت عشان البرنامج بيتبني على جهازك. شغّل الـ Dock وجرّب الاختصارات من الكيبورد قبل ما تسجّلها في إعدادات التاتش باد. لو نزّلت النسخة الرسمية من الموقع هتاخد البرنامج الأصلي من غير التعديلات.
