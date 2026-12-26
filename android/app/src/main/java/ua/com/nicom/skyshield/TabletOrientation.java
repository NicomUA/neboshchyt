package ua.com.nicom.skyshield;

import android.content.pm.ActivityInfo;

final class TabletOrientation {

  static boolean isTablet(int widthPixels, int heightPixels, float density) {
    return Math.min(widthPixels, heightPixels) / density >= 600;
  }

  static int requestedOrientation(boolean tablet, int preference) {
    if (!tablet) {
      return ActivityInfo.SCREEN_ORIENTATION_PORTRAIT;
    }
    switch (preference) {
      case 0:
        return ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED;
      case 2:
        return ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE;
      default:
        return ActivityInfo.SCREEN_ORIENTATION_PORTRAIT;
    }
  }
}
