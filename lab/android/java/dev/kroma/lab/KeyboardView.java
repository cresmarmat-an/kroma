package dev.kroma.lab;

import android.content.Context;
import android.text.Editable;
import android.text.InputType;
import android.text.Selection;
import android.text.SpannableStringBuilder;
import android.view.KeyEvent;
import android.view.View;
import android.view.inputmethod.BaseInputConnection;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputConnection;
import android.view.inputmethod.InputMethodManager;

/** An invisible view that the phone's keyboard types into. */
final class KeyboardView extends View {
    private final Editable text = new SpannableStringBuilder();
    private final InputMethodManager keyboards;

    KeyboardView(Context context) {
        super(context);
        keyboards = context.getSystemService(InputMethodManager.class);
        Selection.setSelection(text, 0);
        setFocusable(true);
        setFocusableInTouchMode(true);
    }

    private static native void changed(String text, int unsureStart, int unsureEnd);

    void open() {
        requestFocus();
        keyboards.showSoftInput(this, 0);
    }

    @Override
    public boolean onCheckIsTextEditor() {
        return true;
    }

    @Override
    public InputConnection onCreateInputConnection(EditorInfo info) {
        info.inputType = InputType.TYPE_CLASS_TEXT
                | InputType.TYPE_TEXT_FLAG_AUTO_CORRECT
                | InputType.TYPE_TEXT_FLAG_CAP_SENTENCES;
        info.imeOptions = EditorInfo.IME_FLAG_NO_FULLSCREEN | EditorInfo.IME_ACTION_DONE;
        info.initialSelStart = Selection.getSelectionStart(text);
        info.initialSelEnd = Selection.getSelectionEnd(text);
        return new Line();
    }

    /** Tells the keyboard and Rust what the text is now. */
    private void report() {
        int unsureStart = BaseInputConnection.getComposingSpanStart(text);
        int unsureEnd = BaseInputConnection.getComposingSpanEnd(text);
        keyboards.updateSelection(this, Selection.getSelectionStart(text),
                Selection.getSelectionEnd(text), unsureStart, unsureEnd);
        changed(text.toString(), unsureStart, unsureEnd);
    }

    /** What the keyboard talks to. Android's own code does the editing. */
    private final class Line extends BaseInputConnection {
        Line() {
            super(KeyboardView.this, true);
        }

        @Override
        public Editable getEditable() {
            return text;
        }

        @Override
        public boolean commitText(CharSequence words, int cursor) {
            return reported(super.commitText(words, cursor));
        }

        @Override
        public boolean setComposingText(CharSequence words, int cursor) {
            return reported(super.setComposingText(words, cursor));
        }

        @Override
        public boolean setComposingRegion(int start, int end) {
            return reported(super.setComposingRegion(start, end));
        }

        @Override
        public boolean finishComposingText() {
            return reported(super.finishComposingText());
        }

        @Override
        public boolean deleteSurroundingText(int before, int after) {
            return reported(super.deleteSurroundingText(before, after));
        }

        @Override
        public boolean setSelection(int start, int end) {
            return reported(super.setSelection(start, end));
        }

        /** Some keyboards send Backspace and Enter as key presses. */
        @Override
        public boolean sendKeyEvent(KeyEvent event) {
            if (event.getAction() != KeyEvent.ACTION_DOWN) {
                return true;
            }
            if (event.getKeyCode() == KeyEvent.KEYCODE_DEL) {
                int start = Selection.getSelectionStart(text);
                if (start != Selection.getSelectionEnd(text)) {
                    return commitText("", 1);
                }
                return start == 0 || deleteSurroundingText(1, 0);
            }
            int letter = event.getKeyCode() == KeyEvent.KEYCODE_ENTER ? '\n' : event.getUnicodeChar();
            return letter == 0 || commitText(new String(Character.toChars(letter)), 1);
        }

        private boolean reported(boolean done) {
            report();
            return done;
        }
    }
}
