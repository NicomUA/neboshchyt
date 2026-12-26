package ua.com.nicom.skyshield;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertTrue;

import android.content.pm.ActivityInfo;
import org.junit.Test;

public final class TabletOrientationTest {

  @Test
  public void tabletClassificationUsesSmallestWidthInDp() {
    assertFalse(TabletOrientation.isTablet(599));
    assertTrue(TabletOrientation.isTablet(600));
  }

  @Test
  public void phonesRemainPortraitForEveryPreference() {
    for (int preference = 0; preference <= 2; preference++) {
      assertEquals(
        ActivityInfo.SCREEN_ORIENTATION_PORTRAIT,
        TabletOrientation.requestedOrientation(false, preference)
      );
    }
  }

  @Test
  public void tabletsUseTheSelectedOrientation() {
    assertEquals(
      ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED,
      TabletOrientation.requestedOrientation(true, 0)
    );
    assertEquals(
      ActivityInfo.SCREEN_ORIENTATION_PORTRAIT,
      TabletOrientation.requestedOrientation(true, 1)
    );
    assertEquals(
      ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE,
      TabletOrientation.requestedOrientation(true, 2)
    );
  }
}
