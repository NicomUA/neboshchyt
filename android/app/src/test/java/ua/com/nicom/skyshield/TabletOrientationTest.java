package ua.com.nicom.skyshield;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertTrue;

import android.content.pm.ActivityInfo;
import java.io.File;
import javax.xml.parsers.DocumentBuilderFactory;
import org.junit.Test;
import org.w3c.dom.Element;
import org.w3c.dom.NodeList;

public final class TabletOrientationTest {

  @Test
  public void tabletClassificationUsesPhysicalSmallestWidthInDp() {
    assertFalse(TabletOrientation.isTablet(1198, 2000, 2f));
    assertFalse(TabletOrientation.isTablet(2000, 1198, 2f));
    assertTrue(TabletOrientation.isTablet(1200, 2000, 2f));
    assertTrue(TabletOrientation.isTablet(2000, 1200, 2f));
  }

  @Test
  public void letterboxedTabletRemainsTabletInBothDisplayOrientations() {
    // A 480dp-wide activity is letterboxed inside a 600dp-wide display.
    assertTrue(TabletOrientation.isTablet(1200, 2000, 2f));
    assertTrue(TabletOrientation.isTablet(2000, 1200, 2f));
    assertEquals(
      ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE,
      TabletOrientation.requestedOrientation(
        TabletOrientation.isTablet(1200, 2000, 2f),
        2
      )
    );
  }

  @Test
  public void initialAutoOrientationUsesDeviceSize() {
    assertEquals(
      ActivityInfo.SCREEN_ORIENTATION_PORTRAIT,
      TabletOrientation.requestedOrientation(
        TabletOrientation.isTablet(1198, 2000, 2f),
        0
      )
    );
    assertEquals(
      ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED,
      TabletOrientation.requestedOrientation(
        TabletOrientation.isTablet(1200, 2000, 2f),
        0
      )
    );
  }

  @Test
  public void manifestAllowsTabletOrientationAndResizing() throws Exception {
    DocumentBuilderFactory factory = DocumentBuilderFactory.newInstance();
    factory.setNamespaceAware(true);
    NodeList activities = factory
      .newDocumentBuilder()
      .parse(new File("src/main/AndroidManifest.xml"))
      .getElementsByTagName("activity");
    String android = "http://schemas.android.com/apk/res/android";
    Element activity = null;
    for (int i = 0; i < activities.getLength(); i++) {
      Element candidate = (Element) activities.item(i);
      if (".MainActivity".equals(candidate.getAttributeNS(android, "name"))) {
        activity = candidate;
        break;
      }
    }
    assertTrue(activity != null);
    assertEquals(
      "unspecified",
      activity.getAttributeNS(android, "screenOrientation")
    );
    assertFalse(
      "false".equals(activity.getAttributeNS(android, "resizeableActivity"))
    );
    Element application = (Element) activity.getParentNode();
    assertFalse(
      "false".equals(application.getAttributeNS(android, "resizeableActivity"))
    );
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
