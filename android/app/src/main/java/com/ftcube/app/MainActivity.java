package com.ftcube.app;

import android.app.Activity;
import android.content.Intent;
import android.graphics.Color;
import android.graphics.Typeface;
import android.net.Uri;
import android.os.Bundle;
import android.os.ParcelFileDescriptor;
import android.view.View;
import android.view.ViewGroup;
import android.widget.Button;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

public final class MainActivity extends Activity {
    private static final int REQUEST_DISC = 0x465443;

    static {
        System.loadLibrary("ftcube");
    }

    private TextView status;

    public static native String nativeCoreVersion();

    public static native String nativeInspectDisc(int fd);

    public static native String nativeSelfTest();

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        setContentView(buildUi());

        status.setText(
                "Rust core loaded.\n\n"
                        + nativeCoreVersion()
                        + "\n\nThis APK is the Android/Rust foundation, not a playable "
                        + "GameCube emulator yet.\n\n"
                        + "Select a GameCube ISO/GCM to inspect its disc header, or run "
                        + "the CPU/memory self-test."
        );
    }

    private View buildUi() {
        int pad = dp(24);

        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setPadding(pad, pad, pad, pad);
        root.setBackgroundColor(Color.rgb(12, 14, 18));

        TextView title = new TextView(this);
        title.setText("FtCube");
        title.setTextColor(Color.WHITE);
        title.setTextSize(38);
        title.setTypeface(Typeface.DEFAULT, Typeface.BOLD);
        root.addView(title);

        TextView subtitle = new TextView(this);
        subtitle.setText("GameCube emulation research shell  \u00b7  Rust core");
        subtitle.setTextColor(Color.rgb(122, 162, 255));
        subtitle.setTextSize(15);
        subtitle.setPadding(0, 0, 0, dp(20));
        root.addView(subtitle);

        LinearLayout actions = new LinearLayout(this);
        actions.setOrientation(LinearLayout.HORIZONTAL);

        Button pick = new Button(this);
        pick.setText("Select ISO/GCM");
        pick.setAllCaps(false);
        LinearLayout.LayoutParams pickParams =
                new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f);
        pickParams.setMargins(0, 0, dp(8), dp(16));
        pick.setLayoutParams(pickParams);
        pick.setOnClickListener(view -> pickDisc());
        actions.addView(pick);

        Button selfTest = new Button(this);
        selfTest.setText("Core self-test");
        selfTest.setAllCaps(false);
        LinearLayout.LayoutParams testParams =
                new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f);
        testParams.setMargins(dp(8), 0, 0, dp(16));
        selfTest.setLayoutParams(testParams);
        selfTest.setOnClickListener(view -> status.setText(nativeSelfTest()));
        actions.addView(selfTest);

        root.addView(actions);

        TextView statusLabel = new TextView(this);
        statusLabel.setText("STATUS");
        statusLabel.setTextColor(Color.rgb(122, 162, 255));
        statusLabel.setTextSize(12);
        statusLabel.setTypeface(Typeface.MONOSPACE, Typeface.BOLD);
        statusLabel.setPadding(0, dp(8), 0, dp(8));
        root.addView(statusLabel);

        status = new TextView(this);
        status.setTextColor(Color.rgb(216, 222, 233));
        status.setTextSize(14);
        status.setTypeface(Typeface.MONOSPACE);
        status.setTextIsSelectable(true);
        status.setLineSpacing(dp(3), 1f);
        status.setPadding(dp(16), dp(16), dp(16), dp(16));
        status.setBackgroundColor(Color.rgb(20, 24, 31));
        root.addView(status);

        TextView note = new TextView(this);
        note.setText(
                "\nDisc images and BIOS dumps are not bundled. Only use media you "
                        + "legally own. Rendering, CPU JIT, audio and the Vulkan GX "
                        + "backend are the next milestones."
        );
        note.setTextColor(Color.rgb(142, 150, 164));
        note.setTextSize(12);
        note.setLineSpacing(dp(2), 1f);
        root.addView(note);

        ScrollView scroll = new ScrollView(this);
        scroll.setBackgroundColor(Color.rgb(12, 14, 18));
        scroll.addView(
                root,
                new ScrollView.LayoutParams(
                        ViewGroup.LayoutParams.MATCH_PARENT,
                        ViewGroup.LayoutParams.WRAP_CONTENT
                )
        );
        return scroll;
    }

    private void pickDisc() {
        Intent intent = new Intent(Intent.ACTION_OPEN_DOCUMENT);
        intent.addCategory(Intent.CATEGORY_OPENABLE);
        intent.setType("*/*");
        try {
            startActivityForResult(intent, REQUEST_DISC);
        } catch (Exception error) {
            status.setText("Could not open the file picker:\n" + error);
        }
    }

    @Override
    protected void onActivityResult(int requestCode, int resultCode, Intent data) {
        super.onActivityResult(requestCode, resultCode, data);
        if (requestCode != REQUEST_DISC || resultCode != RESULT_OK || data == null) {
            return;
        }

        Uri uri = data.getData();
        if (uri == null) {
            status.setText("No file was selected.");
            return;
        }

        status.setText("Reading disc header...\n\n" + uri);
        try (ParcelFileDescriptor descriptor =
                     getContentResolver().openFileDescriptor(uri, "r")) {
            if (descriptor == null) {
                status.setText("Could not open the selected file.");
                return;
            }
            int fd = descriptor.detachFd();
            String report = nativeInspectDisc(fd);
            status.setText(report + "\n\nSource: " + uri.getLastPathSegment());
        } catch (Exception error) {
            status.setText("Could not read the selected disc:\n" + error);
        }
    }

    private int dp(int value) {
        return Math.round(value * getResources().getDisplayMetrics().density);
    }
}
