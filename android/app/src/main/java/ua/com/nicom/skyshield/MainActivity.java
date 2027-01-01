package ua.com.nicom.skyshield;

import android.content.ClipData;
import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.Color;
import android.graphics.Point;
import android.media.AudioManager;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.os.SystemClock;
import android.os.VibrationEffect;
import android.os.Vibrator;
import android.util.DisplayMetrics;
import android.view.Display;
import android.view.KeyEvent;
import android.view.PixelCopy;
import android.view.Surface;
import android.view.View;
import android.view.Window;
import android.widget.Toast;
import android.window.OnBackInvokedCallback;
import android.window.OnBackInvokedDispatcher;
import dev.gpui.mobile.GpuiInputActivity;
import java.io.ByteArrayOutputStream;
import java.util.UUID;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.TimeoutException;

public final class MainActivity extends GpuiInputActivity {

  static {
    // NativeActivity loads its library through native code; Java JNI lookup needs it too.
    System.loadLibrary("skyshield_game");
  }

  private static final String LAUNCH_ID = "launch_id";
  private final GestureBackToExit gestureBackToExit = new GestureBackToExit();
  private long launchId;
  private OnBackInvokedCallback backCallback;
  private final BackLifecycle backLifecycle = new BackLifecycle();
  private boolean statusBarStylePending;
  private int statusBarColor;
  private boolean statusBarDarkBackground;

  private native void nativeBack(long lifecycle, long pressedAt);

  private native void clearPendingBack();

  @Override
  public void onCreate(Bundle savedInstanceState) {
    launchId =
      savedInstanceState != null && savedInstanceState.containsKey(LAUNCH_ID)
        ? savedInstanceState.getLong(LAUNCH_ID)
        : UUID.randomUUID().getMostSignificantBits();
    setRequestedOrientation(
      TabletOrientation.requestedOrientation(isTablet(), 0)
    );
    super.onCreate(savedInstanceState);
    setVolumeControlStream(AudioManager.STREAM_MUSIC);
    enableEdgeToEdge();
    // API 33+ routes both the back gesture and the nav-bar button here.
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
      backCallback = this::requestBack;
      getOnBackInvokedDispatcher().registerOnBackInvokedCallback(
        OnBackInvokedDispatcher.PRIORITY_DEFAULT,
        backCallback
      );
    }
  }

  @Override
  protected void onResume() {
    super.onResume();
    backLifecycle.resume();
  }

  @Override
  protected void onPause() {
    clearPendingBack();
    backLifecycle.pause();
    gestureBackToExit.reset();
    super.onPause();
  }

  @Override
  protected void onSaveInstanceState(Bundle outState) {
    outState.putLong(LAUNCH_ID, launchId);
    super.onSaveInstanceState(outState);
  }

  @SuppressWarnings("deprecation")
  public boolean isTablet() {
    Display display = getWindowManager().getDefaultDisplay();
    Point size = new Point();
    DisplayMetrics metrics = new DisplayMetrics();
    display.getRealSize(size);
    display.getRealMetrics(metrics);
    return TabletOrientation.isTablet(size.x, size.y, metrics.density);
  }

  public void setTabletOrientation(int preference) {
    runOnUiThread(() -> {
      if (isFinishing() || isDestroyed()) {
        return;
      }
      setRequestedOrientation(
        TabletOrientation.requestedOrientation(isTablet(), preference)
      );
    });
  }

  private static final int NOTIFICATION_PERMISSION_REQUEST = 1501;
  private int pendingNotifyHour = 15;
  private int pendingNotifyMinute = 0;
  private String pendingNotifyTitle = "";
  private String pendingNotifyBody = "";

  public void setDailyNotification(
    boolean enabled,
    int hour,
    int minute,
    String title,
    String body
  ) {
    runOnUiThread(() -> {
      if (isFinishing() || isDestroyed()) {
        return;
      }
      if (!enabled) {
        cancelDailyNotification();
        return;
      }
      pendingNotifyHour = hour;
      pendingNotifyMinute = minute;
      pendingNotifyTitle = title != null ? title : "";
      pendingNotifyBody = body != null ? body : "";
      if (
        Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU &&
        checkSelfPermission(android.Manifest.permission.POST_NOTIFICATIONS) !=
          android.content.pm.PackageManager.PERMISSION_GRANTED
      ) {
        requestPermissions(
          new String[] { android.Manifest.permission.POST_NOTIFICATIONS },
          NOTIFICATION_PERMISSION_REQUEST
        );
        return;
      }
      scheduleDailyNotification(hour, minute, pendingNotifyTitle, pendingNotifyBody);
    });
  }

  @Override
  public void onRequestPermissionsResult(
    int requestCode,
    String[] permissions,
    int[] grantResults
  ) {
    super.onRequestPermissionsResult(requestCode, permissions, grantResults);
    if (
      requestCode == NOTIFICATION_PERMISSION_REQUEST &&
      grantResults.length > 0 &&
      grantResults[0] == android.content.pm.PackageManager.PERMISSION_GRANTED
    ) {
      scheduleDailyNotification(
        pendingNotifyHour,
        pendingNotifyMinute,
        pendingNotifyTitle,
        pendingNotifyBody
      );
    }
  }

  private void scheduleDailyNotification(
    int hour,
    int minute,
    String title,
    String body
  ) {
    android.app.AlarmManager alarm = (android.app.AlarmManager) getSystemService(
      Context.ALARM_SERVICE
    );
    if (alarm == null) {
      return;
    }
    android.content.Intent intent = new android.content.Intent(
      this,
      DailyNotificationReceiver.class
    );
    intent.putExtra(DailyNotificationReceiver.EXTRA_TITLE, title);
    intent.putExtra(DailyNotificationReceiver.EXTRA_BODY, body);
    android.app.PendingIntent pending = android.app.PendingIntent.getBroadcast(
      this,
      DailyNotificationReceiver.NOTIFICATION_ID,
      intent,
      android.app.PendingIntent.FLAG_UPDATE_CURRENT |
        android.app.PendingIntent.FLAG_IMMUTABLE
    );
    java.util.Calendar target = java.util.Calendar.getInstance();
    target.set(java.util.Calendar.HOUR_OF_DAY, hour);
    target.set(java.util.Calendar.MINUTE, minute);
    target.set(java.util.Calendar.SECOND, 0);
    target.set(java.util.Calendar.MILLISECOND, 0);
    if (target.getTimeInMillis() <= System.currentTimeMillis()) {
      target.add(java.util.Calendar.DAY_OF_YEAR, 1);
    }
    alarm.setInexactRepeating(
      android.app.AlarmManager.RTC_WAKEUP,
      target.getTimeInMillis(),
      android.app.AlarmManager.INTERVAL_DAY,
      pending
    );
  }

  private void cancelDailyNotification() {
    android.app.AlarmManager alarm = (android.app.AlarmManager) getSystemService(
      Context.ALARM_SERVICE
    );
    if (alarm == null) {
      return;
    }
    android.content.Intent intent = new android.content.Intent(
      this,
      DailyNotificationReceiver.class
    );
    android.app.PendingIntent pending = android.app.PendingIntent.getBroadcast(
      this,
      DailyNotificationReceiver.NOTIFICATION_ID,
      intent,
      android.app.PendingIntent.FLAG_UPDATE_CURRENT |
        android.app.PendingIntent.FLAG_IMMUTABLE
    );
    alarm.cancel(pending);
  }

  public long getLaunchId() {
    return launchId;
  }

  public void shareImage(String path, String text) {
    runOnUiThread(() -> {
      if (isFinishing() || isDestroyed() || path == null || path.isEmpty()) {
        return;
      }
      try {
        java.io.File file = new java.io.File(path);
        if (!file.exists()) {
          return;
        }
        android.net.Uri uri = androidx.core.content.FileProvider.getUriForFile(
          this,
          getPackageName() + ".fileprovider",
          file
        );
        android.content.Intent intent = new android.content.Intent(
          android.content.Intent.ACTION_SEND
        );
        intent.setType("image/png");
        intent.putExtra(android.content.Intent.EXTRA_STREAM, uri);
        intent.setClipData(ClipData.newRawUri("", uri));
        if (text != null && !text.isEmpty()) {
          intent.putExtra(android.content.Intent.EXTRA_TEXT, text);
        }
        intent.addFlags(android.content.Intent.FLAG_GRANT_READ_URI_PERMISSION);
        startActivity(android.content.Intent.createChooser(intent, null));
      } catch (RuntimeException ignored) {
        // Sharing is optional on devices without a matching handler or provider.
      }
    });
  }

  public void copyText(String text) {
    runOnUiThread(() -> {
      if (isFinishing() || isDestroyed() || text == null || text.isEmpty()) {
        return;
      }
      try {
        android.content.ClipboardManager clipboard =
          (android.content.ClipboardManager) getSystemService(Context.CLIPBOARD_SERVICE);
        if (clipboard != null) {
          clipboard.setPrimaryClip(ClipData.newPlainText("Sky Shield", text));
        }
      } catch (RuntimeException ignored) {
        // Clipboard access is optional if the system service is unavailable.
      }
    });
  }

  // Called from a Rust worker with the exact surface GPUI renders into.
  public byte[] captureFeedbackScreenshot(
    Surface surface,
    int width,
    int height
  ) {
    if (Looper.myLooper() == Looper.getMainLooper() || !surface.isValid()) {
      return null;
    }
    try {
      Bitmap bitmap = Bitmap.createBitmap(
        width,
        height,
        Bitmap.Config.ARGB_8888
      );
      CompletableFuture<Integer> copy = new CompletableFuture<>();
      PixelCopy.request(
        surface,
        bitmap,
        copy::complete,
        new Handler(Looper.getMainLooper())
      );
      // On timeout the copy may still be in flight, so don't recycle its bitmap.
      int result = copy.get(1, TimeUnit.SECONDS);
      try {
        if (result != PixelCopy.SUCCESS) {
          return null;
        }
        ByteArrayOutputStream png = new ByteArrayOutputStream();
        return bitmap.compress(Bitmap.CompressFormat.PNG, 100, png)
          ? png.toByteArray()
          : null;
      } finally {
        bitmap.recycle();
      }
    } catch (InterruptedException ignored) {
      Thread.currentThread().interrupt();
      return null;
    } catch (ExecutionException | TimeoutException | RuntimeException ignored) {
      return null;
    }
  }

  // NativeActivity takes the window's input queue, so Java dispatchKeyEvent never
  // runs. The Rust input loop consumes volume keys and calls back into this method.
  public void adjustVolume(int keyCode) {
    AudioManager audio = (AudioManager) getSystemService(Context.AUDIO_SERVICE);
    if (audio == null) {
      return;
    }
    int direction;
    if (keyCode == KeyEvent.KEYCODE_VOLUME_UP) {
      direction = AudioManager.ADJUST_RAISE;
    } else if (keyCode == KeyEvent.KEYCODE_VOLUME_DOWN) {
      direction = AudioManager.ADJUST_LOWER;
    } else {
      direction = audio.isStreamMute(AudioManager.STREAM_MUSIC)
        ? AudioManager.ADJUST_UNMUTE
        : AudioManager.ADJUST_MUTE;
    }
    try {
      audio.adjustStreamVolume(
        AudioManager.STREAM_MUSIC,
        direction,
        AudioManager.FLAG_SHOW_UI
      );
    } catch (RuntimeException ignored) {
      // System volume is not worth crashing the game over.
    }
  }

  @Override
  public void onDestroy() {
    if (backCallback != null) {
      getOnBackInvokedDispatcher().unregisterOnBackInvokedCallback(
        backCallback
      );
    }
    super.onDestroy();
  }

  private int lastImeInsetDp = 0;
  private int lastNavBarInsetDp = 0;
  private boolean lastImeVisible = false;

  // Lay the native surface out behind the system bars so the content rect
  // (and thus gpui-mobile's safe-area insets) reports the status bar height.
  // The Rust UI pads itself by that inset.
  private void enableEdgeToEdge() {
    Window window = getWindow();
    window.setStatusBarColor(Color.TRANSPARENT);
    View decor = window.getDecorView();
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
      window.setDecorFitsSystemWindows(false);
      // Edge-to-edge disables adjustResize on API 30+, so forward IME insets
      // to Rust and report dismissals that skip onKeyPreIme (e.g. down arrow).
      decor.setOnApplyWindowInsetsListener((view, insets) -> {
        int imeBottomPx = insets.getInsets(
          android.view.WindowInsets.Type.ime()
        ).bottom;
        boolean imeVisible =
          insets.isVisible(android.view.WindowInsets.Type.ime()) &&
          imeBottomPx > 0;
        float density = getResources().getDisplayMetrics().density;
        int imeBottomDp = Math.round(imeBottomPx / Math.max(density, 1f));
        if (imeBottomDp != lastImeInsetDp) {
          lastImeInsetDp = imeBottomDp;
          nativeImeInset(imeBottomDp);
        }
        int navBottomPx = insets.getInsets(
          android.view.WindowInsets.Type.navigationBars()
        ).bottom;
        int navBottomDp = Math.round(navBottomPx / Math.max(density, 1f));
        if (navBottomDp != lastNavBarInsetDp) {
          lastNavBarInsetDp = navBottomDp;
          nativeNavBarInset(navBottomDp);
        }
        if (lastImeVisible && !imeVisible) {
          notifyKeyboardDismissed();
        }
        lastImeVisible = imeVisible;
        return view.onApplyWindowInsets(insets);
      });
    } else {
      decor.setSystemUiVisibility(
        View.SYSTEM_UI_FLAG_LAYOUT_STABLE |
          View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN
      );
    }
  }

  private static native void nativeImeInset(int bottomDp);

  private static native void nativeNavBarInset(int bottomDp);

  public void setStatusBarStyle(int color, boolean darkBackground) {
    runOnUiThread(() -> {
      if (isFinishing() || isDestroyed()) {
        return;
      }
      statusBarColor = color;
      statusBarDarkBackground = darkBackground;
      statusBarStylePending = true;
      applyStatusBarStyle();
    });
  }

  @Override
  public void onAttachedToWindow() {
    super.onAttachedToWindow();
    applyStatusBarStyle();
  }

  @Override
  public void onWindowFocusChanged(boolean hasFocus) {
    super.onWindowFocusChanged(hasFocus);
    if (hasFocus) {
      applyStatusBarStyle();
    }
  }

  private void applyStatusBarStyle() {
    if (!statusBarStylePending || isFinishing() || isDestroyed()) {
      return;
    }
    Window window = getWindow();
    window.setStatusBarColor(statusBarColor | 0xff000000);
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
      android.view.WindowInsetsController controller =
        window.getInsetsController();
      if (controller == null) {
        return;
      }
      int mask =
        android.view.WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS;
      controller.setSystemBarsAppearance(
        statusBarDarkBackground ? 0 : mask,
        mask
      );
    } else {
      View decor = window.getDecorView();
      int flags = decor.getSystemUiVisibility();
      int mask = View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR;
      decor.setSystemUiVisibility(
        statusBarDarkBackground ? flags & ~mask : flags | mask
      );
    }
    statusBarStylePending = false;
  }

  public void playHaptic(int cue) {
    long[] timings;
    int[] amplitudes = null;
    switch (cue) {
      case 0:
        timings = new long[] { 0, 30 };
        break;
      case 1:
        timings = new long[] { 0, 40, 60, 80 };
        break;
      case 2:
        timings = new long[] { 0, 100, 60, 100 };
        break;
      case 3:
        timings = new long[] { 0, 20, 60, 35 };
        amplitudes = new int[] { 0, 90, 0, 200 };
        break;
      case 4:
        timings = new long[] { 0, 35, 60, 20 };
        amplitudes = new int[] { 0, 200, 0, 90 };
        break;
      case 5:
        timings = new long[] { 0, 70, 40, 70, 40, 70 };
        amplitudes = new int[] { 0, 255, 0, 255, 0, 255 };
        break;
      default:
        return;
    }
    try {
      Vibrator vibrator = (Vibrator) getSystemService(VIBRATOR_SERVICE);
      if (vibrator != null && vibrator.hasVibrator()) {
        VibrationEffect effect =
          amplitudes == null
            ? VibrationEffect.createWaveform(timings, -1)
            : VibrationEffect.createWaveform(timings, amplitudes, -1);
        vibrator.vibrate(effect);
      }
    } catch (RuntimeException ignored) {
      // Haptics are optional on devices without a working vibrator service.
    }
  }

  private void requestBack() {
    if (lastImeVisible && hideSoftKeyboard()) {
      lastImeVisible = false;
      return;
    }
    long pressedAt = SystemClock.elapsedRealtime();
    long generation = backLifecycle.generation();
    if (backLifecycle.accepts(generation)) {
      nativeBack(generation, pressedAt);
    }
  }

  public void legacyBackKey() {
    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) {
      // shortcut: GPUI drops the native event time; upgrade when its key callback exposes it.
      long pressedAt = SystemClock.elapsedRealtime();
      long generation = backLifecycle.generation();
      runOnUiThread(() -> {
        if (lastImeVisible && hideSoftKeyboard()) {
          lastImeVisible = false;
          return;
        }
        if (backLifecycle.accepts(generation)) {
          nativeBack(generation, pressedAt);
        }
      });
    }
  }

  public void completeBackPress(
    long generation,
    long pressedAt,
    boolean exitCandidate
  ) {
    runOnUiThread(() -> {
      if (
        !backLifecycle.accepts(generation) || isFinishing() || isDestroyed()
      ) {
        return;
      }
      if (!exitCandidate) {
        gestureBackToExit.reset();
      } else if (gestureBackToExit.shouldExit(pressedAt)) {
        finish();
      } else {
        Toast.makeText(
          this,
          "Press back again to exit",
          Toast.LENGTH_SHORT
        ).show();
      }
    });
  }
}
