# Keep app entry points and JNI-invoked classes/methods intact under R8.
-keep class ua.com.nicom.skyshield.** { *; }
-keepclasseswithmembernames class * {
  native <methods>;
}
