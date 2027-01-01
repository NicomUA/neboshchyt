# Keep app entry points and JNI-invoked classes/methods intact under R8.
-keep class ua.com.nicom.skyshield.** { *; }
# gpui-mobile host classes: Rust calls these by name over JNI (for example
# GpuiPathPicker.openFiles), so R8 cannot see the callers.
-keep class dev.gpui.mobile.** { *; }
-keepclasseswithmembernames class * {
  native <methods>;
}
