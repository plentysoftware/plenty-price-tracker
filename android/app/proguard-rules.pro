# The classes Android or Rust find by name (the release build's R8 must keep them): plenty-shell's, and the
# manifest's own (0.1.0's names kept, the widget, the app-settings entry, the join link).
-keep class org.plentysoftware.shell.** { *; }
-keep class org.plentysoftware.pricetracker.** { *; }
-keep class org.plentysoftware.connect.** { *; }
-keepclasseswithmembernames class * { native <methods>; }
-dontwarn androidx.activity.result.contract.ActivityResultContract
