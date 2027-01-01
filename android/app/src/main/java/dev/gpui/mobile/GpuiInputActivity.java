package dev.gpui.mobile;

import android.app.NativeActivity;
import android.content.pm.PackageManager;
import android.os.Bundle;
import android.text.Editable;
import android.text.InputType;
import android.text.Selection;
import android.text.TextWatcher;
import android.view.KeyEvent;
import android.view.ViewGroup;
import android.view.inputmethod.BaseInputConnection;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputConnection;
import android.view.inputmethod.InputConnectionWrapper;
import android.view.inputmethod.InputMethodManager;
import android.widget.EditText;

/** NativeActivity with a UI-thread InputConnection for multistage IMEs. */
public class GpuiInputActivity extends NativeActivity {
    private InputProxy input;

    @Override protected void onCreate(Bundle state) {
        // NativeActivity's dlopen alone does not register JNI native methods.
        try {
            String library = getPackageManager().getActivityInfo(getComponentName(),
                    PackageManager.GET_META_DATA).metaData.getString("android.app.lib_name");
            if (library != null) System.loadLibrary(library);
        } catch (PackageManager.NameNotFoundException error) {
            throw new IllegalStateException(error);
        }
        super.onCreate(state);
    }

    public void gpuiShowKeyboard(int keyboardType, long session) {
        runOnUiThread(() -> {
            if (input == null) {
                input = new InputProxy();
                input.setAlpha(0f);
                input.setPadding(0, 0, 0, 0);
                addContentView(input, new ViewGroup.LayoutParams(1, 1));
            }
            input.reset(session);
            input.setInputType(inputTypeFor(keyboardType));
            input.setImeOptions(EditorInfo.IME_FLAG_NO_EXTRACT_UI);
            input.requestFocus();
            InputMethodManager imm = (InputMethodManager) getSystemService(INPUT_METHOD_SERVICE);
            imm.restartInput(input);
            imm.showSoftInput(input, InputMethodManager.SHOW_IMPLICIT);
        });
    }

    static int inputTypeFor(int keyboardType) {
        switch (keyboardType) {
            case 1: return InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_EMAIL_ADDRESS;
            case 2: return InputType.TYPE_CLASS_PHONE;
            case 3: return InputType.TYPE_CLASS_NUMBER;
            case 4: return InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_URI;
            case 5: return InputType.TYPE_CLASS_NUMBER | InputType.TYPE_NUMBER_FLAG_DECIMAL;
            default:
                return InputType.TYPE_CLASS_TEXT
                        | InputType.TYPE_TEXT_FLAG_MULTI_LINE
                        | InputType.TYPE_TEXT_FLAG_AUTO_CORRECT
                        | InputType.TYPE_TEXT_FLAG_CAP_SENTENCES;
        }
    }

    public void gpuiHideKeyboard(long session) {
        runOnUiThread(() -> {
            if (input == null) return;
            input.reset(session);
            InputMethodManager imm = (InputMethodManager) getSystemService(INPUT_METHOD_SERVICE);
            imm.hideSoftInputFromWindow(input.getWindowToken(), 0);
            input.clearFocus();
        });
    }

    public void gpuiResetComposition(long session) {
        runOnUiThread(() -> {
            if (input == null) return;
            input.reset(session);
            ((InputMethodManager) getSystemService(INPUT_METHOD_SERVICE)).restartInput(input);
        });
    }

    /** Clear the proxy buffer when GPUI focus moves directly between two inputs. */
    public void resetInputBuffer() {
        runOnUiThread(() -> {
            if (input == null) return;
            input.reset(input.session);
            ((InputMethodManager) getSystemService(INPUT_METHOD_SERVICE)).restartInput(input);
        });
    }

    /** Hide the soft keyboard and clear proxy focus when visible. */
    protected boolean hideSoftKeyboard() {
        if (input == null) return false;
        InputMethodManager imm = (InputMethodManager) getSystemService(INPUT_METHOD_SERVICE);
        if (imm != null) {
            imm.hideSoftInputFromWindow(input.getWindowToken(), 0);
        }
        input.clearFocus();
        input.notifyDismissed();
        return true;
    }

    /** Report that the soft keyboard closed (e.g. nav-bar down arrow or gesture back). */
    protected void notifyKeyboardDismissed() {
        if (input != null) {
            input.notifyDismissed();
        }
    }

    interface ImeSink {
        void send(int kind, String text, int start, int end);
    }

    /**
     * Tracks committed text in InputProxy so it never clears EditText between words.
     * Clearing EditText resets Gboard's caps/decoder state and hides surrounding text.
     */
    static final class ImeSync {
        private String committed = "";
        private boolean marked;

        boolean isMarked() { return marked; }

        void reset() {
            committed = "";
            marked = false;
        }

        void sync(String text, int compStart, int compEnd, int selStart, int selEnd, ImeSink sink) {
            boolean composing = compStart >= 0 && compEnd >= compStart && compEnd <= text.length();
            if (composing) {
                String prefix = text.substring(0, compStart);
                // Extend the marked span to the end so Rust's cursor stays at buffer end.
                String composingTail = text.substring(compStart);
                int relStart = clamp(selStart - compStart, 0, composingTail.length());
                int relEnd = clamp(selEnd - compStart, 0, composingTail.length());
                if (!prefix.equals(committed)) {
                    if (marked) {
                        sink.send(1, "", 0, 0);
                        marked = false;
                    }
                    syncCommitted(prefix, sink);
                }
                sink.send(0, composingTail, relStart, relEnd);
                marked = true;
                return;
            }
            if (marked) {
                if (text.startsWith(committed)) {
                    String replacement = text.substring(committed.length());
                    sink.send(1, replacement, replacement.length(), replacement.length());
                    committed = text;
                    marked = false;
                    return;
                }
                sink.send(1, "", 0, 0);
                marked = false;
            }
            syncCommitted(text, sink);
        }

        private void syncCommitted(String target, ImeSink sink) {
            int common = commonPrefixLength(committed, target);
            int deleteCount = committed.length() - common;
            if (deleteCount > 0) {
                sink.send(2, "", deleteCount, 0);
            }
            if (common < target.length()) {
                String insert = target.substring(common);
                sink.send(1, insert, insert.length(), insert.length());
            }
            committed = target;
        }

        private static int commonPrefixLength(String a, String b) {
            int limit = Math.min(a.length(), b.length());
            int i = 0;
            while (i < limit && a.charAt(i) == b.charAt(i)) i++;
            if (i > 0 && Character.isHighSurrogate(a.charAt(i - 1))) i--;
            return i;
        }

        private static int clamp(int value, int min, int max) {
            return Math.max(min, Math.min(max, value));
        }
    }

    private final class InputProxy extends EditText {
        private long session;
        private int depth;
        private final ImeSync sync = new ImeSync();

        InputProxy() {
            super(GpuiInputActivity.this);
            addTextChangedListener(new TextWatcher() {
                public void beforeTextChanged(CharSequence s, int start, int count, int after) {}
                public void onTextChanged(CharSequence s, int start, int before, int count) {}
                public void afterTextChanged(Editable text) {
                    // Hardware keyboards edit the widget directly, outside its
                    // InputConnection. IME mutations are batched by depth below.
                    if (depth == 0) { depth++; endEdit(); }
                }
            });
        }

        @Override public boolean onKeyDown(int code, KeyEvent event) {
            if (code == KeyEvent.KEYCODE_DEL && getText().length() == 0 && !sync.isMarked()) {
                nativeIme(session, 3, "", 1, 0);
                return true;
            }
            return super.onKeyDown(code, event);
        }

        void reset(long nextSession) {
            depth++;
            getText().clear();
            sync.reset();
            session = nextSession;
            depth = 0;
        }

        void notifyDismissed() {
            nativeIme(session, 5, "", 0, 0);
        }

        private void endEdit() {
            if (--depth != 0) return;
            Editable text = getText();
            int compStart = BaseInputConnection.getComposingSpanStart(text);
            int compEnd = BaseInputConnection.getComposingSpanEnd(text);
            int selStart = Math.max(0, Selection.getSelectionStart(text));
            int selEnd = Math.max(0, Selection.getSelectionEnd(text));
            sync.sync(text.toString(), compStart, compEnd, selStart, selEnd,
                    (kind, value, start, end) -> nativeIme(session, kind, value, start, end));
        }

        @Override public boolean onKeyPreIme(int code, KeyEvent event) {
            if (code == KeyEvent.KEYCODE_BACK && event.getAction() == KeyEvent.ACTION_UP) {
                nativeIme(session, 5, "", 0, 0);
            }
            return super.onKeyPreIme(code, event);
        }

        @Override public InputConnection onCreateInputConnection(EditorInfo info) {
            InputConnection connection = super.onCreateInputConnection(info);
            if (connection == null) return null;
            final long connectionSession = session;
            return new InputConnectionWrapper(connection, false) {
                @Override public boolean beginBatchEdit() {
                    if (connectionSession != session) return false;
                    depth++;
                    return super.beginBatchEdit();
                }
                @Override public boolean endBatchEdit() {
                    if (connectionSession != session) return false;
                    boolean result = super.endBatchEdit();
                    if (depth > 0) endEdit();
                    return result;
                }
                @Override public boolean setComposingText(CharSequence text, int cursor) {
                    if (connectionSession != session) return false;
                    depth++;
                    try { return super.setComposingText(text, cursor); }
                    finally { endEdit(); }
                }
                @Override public boolean setComposingRegion(int start, int end) {
                    if (connectionSession != session) return false;
                    depth++;
                    try { return super.setComposingRegion(start, end); }
                    finally { endEdit(); }
                }
                @Override public boolean finishComposingText() {
                    if (connectionSession != session) return false;
                    depth++;
                    try { return super.finishComposingText(); }
                    finally { endEdit(); }
                }
                @Override public boolean commitText(CharSequence text, int cursor) {
                    if (connectionSession != session) return false;
                    depth++;
                    try { return super.commitText(text, cursor); }
                    finally { endEdit(); }
                }
                @Override public boolean setSelection(int start, int end) {
                    if (connectionSession != session) return false;
                    depth++;
                    try { return super.setSelection(start, end); }
                    finally { endEdit(); }
                }
                @Override public boolean deleteSurroundingText(int before, int after) {
                    if (connectionSession != session) return false;
                    if (getText().length() == 0 && !sync.isMarked()) {
                        nativeIme(session, 2, "", before, after);
                        return true;
                    }
                    depth++;
                    try { return super.deleteSurroundingText(before, after); }
                    finally { endEdit(); }
                }
                @Override public boolean deleteSurroundingTextInCodePoints(int before, int after) {
                    if (connectionSession != session) return false;
                    if (getText().length() == 0 && !sync.isMarked()) {
                        nativeIme(session, 3, "", before, after);
                        return true;
                    }
                    depth++;
                    try { return super.deleteSurroundingTextInCodePoints(before, after); }
                    finally { endEdit(); }
                }
                @Override public boolean sendKeyEvent(KeyEvent event) {
                    if (connectionSession != session) return false;
                    if (event.getKeyCode() == KeyEvent.KEYCODE_DEL) {
                        if (event.getAction() == KeyEvent.ACTION_DOWN) deleteSurroundingText(1, 0);
                        return true;
                    }
                    if (event.getKeyCode() == KeyEvent.KEYCODE_ENTER) {
                        if (event.getAction() == KeyEvent.ACTION_DOWN) commitText("\n", 1);
                        return true;
                    }
                    return super.sendKeyEvent(event);
                }
                @Override public boolean performEditorAction(int action) {
                    if (connectionSession != session) return false;
                    if (action == EditorInfo.IME_ACTION_DONE) {
                        finishComposingText();
                        nativeIme(session, 4, "", 0, 0);
                        return true;
                    }
                    return commitText("\n", 1);
                }
            };
        }
    }

    private static native void nativeIme(long session, int kind, String text, int start, int end);
}
