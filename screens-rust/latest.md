# screens-rust: failure

- commit: 8110a6fb51a86a1429937f37b3eaf7d501c64ee7
- ref: rust
- run: https://github.com/plentysoftware/plenty-price-tracker/actions/runs/49827647071
- time: 2026-12-16T15:08:37Z

## Errors
```
error: could not compile `plenty-price-tracker` (lib) due to 3 previous errors; 2 warnings emitted
note: If the build failed due to a missing target, you can run this command:
note: 
note:     rustup target install x86_64-linux-android
```
## End of the log
```
   Compiling jni v0.21.1
   Compiling vtable v0.5.2 (/home/runner/work/_temp/slint/helper_crates/vtable)
   Compiling ndk v0.9.0
   Compiling chrono v0.4.46
   Compiling markup5ever v0.40.0
   Compiling parley v0.13.0
   Compiling lyon_algorithms v1.0.22
   Compiling taffy v0.15.1
   Compiling i-slint-renderer-skia v1.20.0 (/home/runner/work/_temp/slint/internal/renderers/skia)
   Compiling plenty-protocol v0.28.0 (/home/runner/work/plenty-price-tracker/plenty-price-tracker/plenty-core/crates/plenty-protocol)
   Compiling i-slint-core-macros v1.20.0 (/home/runner/work/_temp/slint/internal/core-macros)
   Compiling constant_time_eq v0.6.2
   Compiling servo_arc v0.5.0
   Compiling sys-locale v0.3.2
   Compiling android-build v0.1.4
   Compiling getrandom v0.4.4
   Compiling slab v0.4.12
   Compiling pin-weak v1.1.0
   Compiling ryu v1.0.23
   Compiling ndk-context v0.1.1
   Compiling android-properties v0.2.2
   Compiling i-slint-core v1.20.0 (/home/runner/work/_temp/slint/internal/core)
   Compiling pdf-writer v0.16.0
   Compiling selectors v0.41.0
   Compiling i-slint-backend-android-activity v1.20.0 (/home/runner/work/_temp/slint/internal/backends/android-activity)
   Compiling plenty-sync v0.28.0 (/home/runner/work/plenty-price-tracker/plenty-price-tracker/plenty-core/crates/plenty-sync)
   Compiling html5ever v0.40.1
   Compiling skia-safe v0.157.0
   Compiling hashlink v0.10.0
   Compiling clru v0.6.3
   Compiling accesskit_consumer v0.39.3
   Compiling extended v0.1.0
   Compiling fallible-iterator v0.3.0
   Compiling ego-tree v0.11.1
   Compiling fallible-streaming-iterator v0.1.9
   Compiling glow v0.18.0
   Compiling rusqlite v0.37.0
   Compiling scraper v0.29.0
   Compiling accesskit_android v0.9.1 (/home/runner/work/plenty-price-tracker/plenty-price-tracker/plenty-core/vendor/accesskit_android-0.9.1)
   Compiling symphonia-format-riff v0.6.1
   Compiling plenty-pdf v0.28.0 (/home/runner/work/plenty-price-tracker/plenty-price-tracker/plenty-core/crates/plenty-pdf)
   Compiling symphonia-bundle-flac v0.6.1
   Compiling symphonia-format-isomp4 v0.6.1
   Compiling symphonia-codec-aac v0.6.1
   Compiling i-slint-backend-selector v1.20.0 (/home/runner/work/_temp/slint/internal/backends/selector)
   Compiling symphonia-bundle-mp3 v0.6.1
   Compiling symphonia-codec-pcm v0.6.1
   Compiling typed-path v0.13.0
   Compiling qrcode v0.15.0
   Compiling plenty-ui v0.28.0 (/home/runner/work/plenty-price-tracker/plenty-price-tracker/plenty-core/crates/plenty-ui)
   Compiling zip v9.9.0
   Compiling symphonia v0.6.1
   Compiling plenty-web v0.28.0 (/home/runner/work/plenty-price-tracker/plenty-price-tracker/plenty-core/crates/plenty-web)
   Compiling plenty-store v0.28.0 (/home/runner/work/plenty-price-tracker/plenty-price-tracker/plenty-core/crates/plenty-store)
   Compiling slint-build v1.20.0 (/home/runner/work/_temp/slint/api/rs/build)
   Compiling md-5 v0.10.6
   Compiling jiff-core v0.1.8
warning: i-slint-backend-android-activity@1.20.0: ANDROID_BUILD_TOOLS_VERSION environment variable is not set, using '37.0.0'.
   Compiling jiff-tzdb v0.1.10
   Compiling jiff v0.2.46
   Compiling plenty-audio v0.28.0 (/home/runner/work/plenty-price-tracker/plenty-price-tracker/plenty-core/crates/plenty-audio)
   Compiling plenty-price-tracker v0.21.0 (/home/runner/work/plenty-price-tracker/plenty-price-tracker/crates/app)
   Compiling pricetracker v0.21.0 (/home/runner/work/plenty-price-tracker/plenty-price-tracker/crates/pricetracker)
   Compiling plenty-backup v0.28.0 (/home/runner/work/plenty-price-tracker/plenty-price-tracker/plenty-core/crates/plenty-backup)
   Compiling slint-macros v1.20.0 (/home/runner/work/_temp/slint/api/rs/macros)
   Compiling pricetracker-logic v0.21.0 (/home/runner/work/plenty-price-tracker/plenty-price-tracker/crates/logic)
   Compiling slint v1.20.0 (/home/runner/work/_temp/slint/api/rs/slint)
   Compiling plenty-shell v0.28.0 (/home/runner/work/plenty-price-tracker/plenty-price-tracker/plenty-core/crates/plenty-shell)
error[E0425]: cannot find type `PlentyTheme` in this scope
  --> src/lib.rs:34:1
   |
34 | plenty_ui::slint_glue!(TrackerWindow, app_icon);
   | ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ not found in this scope
   |
   = note: this error originates in the macro `plenty_ui::slint_glue` (in Nightly builds, run with -Z macro-backtrace for more info)

error[E0308]: mismatched types
   --> src/more.rs:452:15
    |
452 |         keep: data::KEEP_BACKUPS as i64,
    |               ^^^^^^^^^^^^^^^^^^^^^^^^^ expected `usize`, found `i64`

error[E0308]: mismatched types
    --> src/more.rs:470:9
     |
 463 |     plenty_ui::settings::permissions(
     |     -------------------------------- arguments to this function are incorrect
...
 470 |         Vec::<Section>::new(),
     |         ^^^^^^^^^^^^^^^^^^^^^ expected `Vec<Row>`, found `Vec<Section>`
     |
     = note: expected struct `Vec<plenty_ui::settings::Row>`
                found struct `Vec<plenty_ui::settings::Section>`
note: function defined here
    --> /home/runner/work/plenty-price-tracker/plenty-price-tracker/plenty-core/crates/plenty-ui/src/settings.rs:1904:8
     |
1904 | pub fn permissions(needs: &[Need], more: Vec<Row>) -> Page {
     |        ^^^^^^^^^^^

warning: unused variable: `st`
  --> src/more.rs:62:13
   |
62 | fn ctx_with(st: &Ui, phone: &dyn AppPhone, k: &pricetracker_logic::keep::Kept) -> Ctx {
   |             ^^ help: if this is intentional, prefix it with an underscore: `_st`
   |
   = note: `#[warn(unused_variables)]` (part of `#[warn(unused)]`) on by default

warning: unused variable: `win`
   --> src/screens.rs:877:17
    |
877 | fn read_with_me(win: &TrackerWindow, st: &mut Ui, phone: &dyn AppPhone, link: &str) {
    |                 ^^^ help: if this is intentional, prefix it with an underscore: `_win`

Some errors have detailed explanations: E0308, E0425.
For more information about an error, try `rustc --explain E0308`.
warning: `plenty-price-tracker` (lib) generated 2 warnings
error: could not compile `plenty-price-tracker` (lib) due to 3 previous errors; 2 warnings emitted
note: If the build failed due to a missing target, you can run this command:
note: 
note:     rustup target install x86_64-linux-android
```
