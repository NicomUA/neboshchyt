package dev.gpui.mobile;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertNotEquals;

import android.text.InputType;
import org.junit.Test;

public final class GpuiInputActivityTest {

  @Test
  public void defaultTextInputEnablesMultilineAndAutoCorrect() {
    int type = GpuiInputActivity.inputTypeFor(0);
    assertEquals(
      InputType.TYPE_CLASS_TEXT,
      type & InputType.TYPE_MASK_CLASS
    );
    assertNotEquals(0, type & InputType.TYPE_TEXT_FLAG_MULTI_LINE);
    assertNotEquals(0, type & InputType.TYPE_TEXT_FLAG_AUTO_CORRECT);
    assertNotEquals(0, type & InputType.TYPE_TEXT_FLAG_CAP_SENTENCES);
  }

  @Test
  public void specializedInputTypesDoNotEnableAutoCorrect() {
    for (int keyboardType = 1; keyboardType <= 5; keyboardType++) {
      int type = GpuiInputActivity.inputTypeFor(keyboardType);
      assertEquals(0, type & InputType.TYPE_TEXT_FLAG_AUTO_CORRECT);
      assertEquals(0, type & InputType.TYPE_TEXT_FLAG_CAP_SENTENCES);
    }
  }
}
