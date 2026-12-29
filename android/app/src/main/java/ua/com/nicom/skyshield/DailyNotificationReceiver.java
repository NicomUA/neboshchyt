package ua.com.nicom.skyshield;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.os.Build;

public final class DailyNotificationReceiver extends BroadcastReceiver {

  static final String CHANNEL_ID = "daily_watch";
  static final String EXTRA_TITLE = "title";
  static final String EXTRA_BODY = "body";
  static final int NOTIFICATION_ID = 1500;

  @Override
  public void onReceive(Context context, Intent intent) {
    NotificationManager manager = (NotificationManager) context.getSystemService(
      Context.NOTIFICATION_SERVICE
    );
    if (manager == null) {
      return;
    }
    String title = intent.getStringExtra(EXTRA_TITLE);
    String body = intent.getStringExtra(EXTRA_BODY);
    if (title == null || title.isEmpty()) {
      title = context.getString(R.string.app_name);
    }
    if (body == null) {
      body = "";
    }
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
      NotificationChannel channel = new NotificationChannel(
        CHANNEL_ID,
        title,
        NotificationManager.IMPORTANCE_DEFAULT
      );
      manager.createNotificationChannel(channel);
    }
    Intent open = new Intent(context, MainActivity.class);
    open.setFlags(
      Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_CLEAR_TOP
    );
    PendingIntent contentIntent = PendingIntent.getActivity(
      context,
      NOTIFICATION_ID,
      open,
      PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE
    );
    Notification.Builder builder =
      Build.VERSION.SDK_INT >= Build.VERSION_CODES.O
        ? new Notification.Builder(context, CHANNEL_ID)
        : new Notification.Builder(context);
    builder
      .setSmallIcon(R.mipmap.ic_launcher)
      .setContentTitle(title)
      .setContentText(body)
      .setAutoCancel(true)
      .setContentIntent(contentIntent);
    try {
      manager.notify(NOTIFICATION_ID, builder.build());
    } catch (SecurityException ignored) {
      // Notification permission may have been revoked in system settings.
    }
  }
}
