package dev.gpui.mobile;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertNotEquals;

import android.text.InputType;
import java.util.ArrayList;
import java.util.List;
import org.junit.Test;

public final class GpuiInputActivityTest {

  @Test
  public void defaultTextInputEnablesAutoCorrectAndSentenceCaps() {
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

  @Test
  public void imeSyncKeepsCommittedPrefixAcrossWordsAndAutocorrect() {
    GpuiInputActivity.ImeSync sync = new GpuiInputActivity.ImeSync();
    List<String> events = new ArrayList<>();
    GpuiInputActivity.ImeSink sink = (k, t, s, e) ->
      events.add(k + ":" + t + ":" + s + ":" + e);

    // Type "прів", autocorrect to "привіт ", then start next word "як".
    sync.sync("прів", 0, 4, 4, 4, sink);
    sync.sync("привіт ", -1, -1, 7, 7, sink);
    sync.sync("привіт як", 7, 9, 9, 9, sink);
    sync.sync("привіт як ", -1, -1, 10, 10, sink);

    assertEquals(
      List.of(
        "0:прів:4:4",
        "1:привіт :7:7",
        "0:як:2:2",
        "1:як :3:3"
      ),
      events
    );
  }

  @Test
  public void imeSyncHandlesBackspaceAndRecompositionOnCommittedWord() {
    GpuiInputActivity.ImeSync sync = new GpuiInputActivity.ImeSync();
    List<String> events = new ArrayList<>();
    GpuiInputActivity.ImeSink sink = (k, t, s, e) ->
      events.add(k + ":" + t + ":" + s + ":" + e);

    sync.sync("hello ", -1, -1, 6, 6, sink);
    // Backspace deletes space.
    sync.sync("hello", -1, -1, 5, 5, sink);
    // Gboard re-opens composing on "hello" via setComposingRegion(0, 5), then replaces with "hi ".
    sync.sync("hello", 0, 5, 5, 5, sink);
    sync.sync("hi ", -1, -1, 3, 3, sink);

    assertEquals(
      List.of(
        "1:hello :6:6",
        "2::1:0",
        "2::5:0",
        "0:hello:5:5",
        "1:hi :3:3"
      ),
      events
    );
  }

  @Test
  public void imeSyncDoesNotSplitSurrogatePairsWhenDiffing() {
    GpuiInputActivity.ImeSync sync = new GpuiInputActivity.ImeSync();
    List<String> events = new ArrayList<>();
    GpuiInputActivity.ImeSink sink = (k, t, s, e) ->
      events.add(k + ":" + t + ":" + s + ":" + e);

    sync.sync("\uD83D\uDE00", -1, -1, 2, 2, sink);
    sync.sync("\uD83D\uDE01", -1, -1, 2, 2, sink);

    assertEquals(
      List.of(
        "1:\uD83D\uDE00:2:2",
        "2::2:0",
        "1:\uD83D\uDE01:2:2"
      ),
      events
    );
  }
}
