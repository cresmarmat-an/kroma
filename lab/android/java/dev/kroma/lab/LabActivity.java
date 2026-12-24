package dev.kroma.lab;

import android.app.NativeActivity;
import android.os.Bundle;
import android.view.ViewGroup.LayoutParams;

/** Starts the Rust side and gives it a keyboard. */
public final class LabActivity extends NativeActivity {
    static {
        System.loadLibrary("kroma_lab");
    }

    private KeyboardView keyboard;

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        keyboard = new KeyboardView(this);
        // Kroma draws everything. This view is only here because Android wants one to type into.
        addContentView(keyboard, new LayoutParams(1, 1));
    }

    /** Called from Rust, on Rust's own thread. */
    public void showKeyboard() {
        runOnUiThread(keyboard::open);
    }
}
