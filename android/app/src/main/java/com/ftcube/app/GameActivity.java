package com.ftcube.app;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Intent;
import android.graphics.Color;
import android.net.Uri;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.os.ParcelFileDescriptor;
import android.view.Surface;
import android.view.SurfaceHolder;
import android.view.SurfaceView;
import android.view.View;
import android.view.WindowManager;
import android.widget.FrameLayout;
import android.widget.TextView;
import android.widget.Toast;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.io.OutputStreamWriter;
import java.io.PrintWriter;
import java.io.StringWriter;
import java.nio.charset.StandardCharsets;
import java.text.SimpleDateFormat;
import java.util.Date;
import java.util.Locale;
import java.util.concurrent.TimeUnit;

public final class GameActivity extends Activity implements SurfaceHolder.Callback {
    public static final String EXTRA_ISO_URI = "iso_uri";
    private static final int RENDER_WIDTH = 1280;
    private static final int RENDER_HEIGHT = 720;

    static {
        System.loadLibrary("ftcube");
    }

    private static native String nativeRun(int fd, Surface surface, int width, int height);

    private static native void nativeStop();

    private static native void nativeSetPad(
            int buttons,
            int stickX,
            int stickY,
            int substickX,
            int substickY,
            int triggerLeft,
            int triggerRight);

    private static native String nativeStatus();

    private SurfaceView surfaceView;
    private TextView statusView;
    private ParcelFileDescriptor discPfd;
    private Thread emulatorThread;
    private volatile boolean surfaceReady;
    private final Handler uiHandler = new Handler(Looper.getMainLooper());
    private final Runnable statusTick = new Runnable() {
        @Override
        public void run() {
            if (emulatorThread != null) {
                statusView.setText(nativeStatus());
                uiHandler.postDelayed(this, 1000);
            }
        }
    };

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        hideSystemUi();

        String uriString = getIntent().getStringExtra(EXTRA_ISO_URI);
        if (uriString == null) {
            finish();
            return;
        }

        try {
            discPfd = getContentResolver().openFileDescriptor(Uri.parse(uriString), "r");
        } catch (Exception error) {
            showFatal("Could not open the selected disc:\n" + error);
            return;
        }
        if (discPfd == null) {
            showFatal("Could not open the selected disc.");
            return;
        }

        FrameLayout root = new FrameLayout(this);
        surfaceView = new SurfaceView(this);
        surfaceView.getHolder().setFixedSize(RENDER_WIDTH, RENDER_HEIGHT);
        surfaceView.getHolder().addCallback(this);
        root.addView(surfaceView, new FrameLayout.LayoutParams(
                FrameLayout.LayoutParams.MATCH_PARENT,
                FrameLayout.LayoutParams.MATCH_PARENT));

        GamepadView pad = new GamepadView(this);
        root.addView(pad, new FrameLayout.LayoutParams(
                FrameLayout.LayoutParams.MATCH_PARENT,
                FrameLayout.LayoutParams.MATCH_PARENT));

        statusView = new TextView(this);
        statusView.setText("starting Rust core...");
        statusView.setTextColor(Color.WHITE);
        statusView.setTextSize(12);
        statusView.setPadding(24, 16, 24, 16);
        statusView.setBackgroundColor(0x99000000);
        FrameLayout.LayoutParams statusParams = new FrameLayout.LayoutParams(
                FrameLayout.LayoutParams.WRAP_CONTENT,
                FrameLayout.LayoutParams.WRAP_CONTENT);
        statusParams.leftMargin = 24;
        statusParams.topMargin = 16;
        root.addView(statusView, statusParams);

        setContentView(root);
    }

    private void hideSystemUi() {
        getWindow().getDecorView().setSystemUiVisibility(
                View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY
                        | View.SYSTEM_UI_FLAG_FULLSCREEN
                        | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION
                        | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN
                        | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION
                        | View.SYSTEM_UI_FLAG_LAYOUT_STABLE);
    }

    @Override
    public void surfaceCreated(SurfaceHolder holder) {
        surfaceReady = true;
        startEmulator(holder.getSurface());
    }

    @Override
    public void surfaceChanged(SurfaceHolder holder, int format, int width, int height) {
        // The surface is fixed at 1280x720; no reconfigure needed.
    }

    @Override
    public void surfaceDestroyed(SurfaceHolder holder) {
        surfaceReady = false;
        stopEmulator();
    }

    private void startEmulator(Surface surface) {
        if (emulatorThread != null || discPfd == null) {
            return;
        }

        final int fd = discPfd.detachFd();
        discPfd = null;
        final Surface renderSurface = surface;
        emulatorThread = new Thread(() -> {
            String error;
            try {
                error = nativeRun(fd, renderSurface, RENDER_WIDTH, RENDER_HEIGHT);
            } catch (Throwable throwable) {
                error = "native call failed:\n" + stackTraceToString(throwable);
            }
            final String result = error;
            runOnUiThread(() -> onEmulatorFinished(result));
        }, "ftcube-emu");
        emulatorThread.start();
        uiHandler.post(statusTick);
    }

    private void stopEmulator() {
        nativeStop();
        Thread thread = emulatorThread;
        emulatorThread = null;
        uiHandler.removeCallbacks(statusTick);
        if (thread != null) {
            try {
                thread.join(8000);
            } catch (InterruptedException ignored) {
                Thread.currentThread().interrupt();
            }
        }
    }

    private void onEmulatorFinished(String error) {
        emulatorThread = null;
        uiHandler.removeCallbacks(statusTick);
        if (error != null && !error.isEmpty()) {
            // Keep GameActivity open so the user can read and copy the full log.
            // Only the explicit Close/Back buttons should leave the activity.
            showFatal(error);
        }
        // Do not finish() here. Returning to the main menu automatically would
        // remove the error dialog before Copy log can be used.
    }

    private void showFatal(String message) {
        if (isFinishing()) {
            return;
        }

        // Always write a complete on-disk log too; Copy log is a convenience,
        // not the only place the error is preserved.
        String savedLog;
        try {
            savedLog = writeLogToDisk(message);
        } catch (Throwable diskError) {
            savedLog = "could not write log file: " + stackTraceToString(diskError);
        }

        String displayMessage = message + "\n\nLog disk: " + savedLog;

        new AlertDialog.Builder(this)
                .setTitle("FtCube")
                .setMessage(displayMessage)
                .setPositiveButton("Close", (dialog, which) -> finish())
                .setNeutralButton("Copy log", (dialog, which) -> copyFullLog(displayMessage))
                .setCancelable(false)
                .show();
    }

    /**
     * Create a new session folder under app storage with a `log/` subfolder
     * and write one UTF-8 file per error timestamp. No storage permission is
     * needed for app-specific external storage.
     */
    private String writeLogToDisk(String message) throws Exception {
        String stamp = timestamp();

        File base = getExternalFilesDir(null);
        if (base == null) {
            base = getFilesDir();
        }

        File root = new File(base, "FtCube-logs");
        File session = new File(root, stamp);
        File logDir = new File(session, "log");
        if (!logDir.isDirectory() && !logDir.mkdirs() && !logDir.isDirectory()) {
            throw new Exception("could not create log directory: " + logDir.getAbsolutePath());
        }

        File logFile = new File(logDir, stamp + ".txt");
        String full = "FtCube error\n\n"
                + message
                + "\n\n--- logcat ---\n"
                + readOwnLogcat()
                + "\n";

        try (OutputStreamWriter writer = new OutputStreamWriter(
                new FileOutputStream(logFile, false),
                StandardCharsets.UTF_8)) {
            writer.write(full);
            writer.flush();
        }

        return logFile.getAbsolutePath();
    }

    private static String timestamp() {
        return new SimpleDateFormat("yyyy-MM-dd_HH-mm-ss", Locale.US).format(new Date());
    }

    /** Copy the full error message plus recent logcat for this app process. */
    private void copyFullLog(String message) {
        String full = "FtCube error\n\n"
                + message
                + "\n\n--- logcat ---\n"
                + readOwnLogcat();

        ClipboardManager clipboard = (ClipboardManager) getSystemService(CLIPBOARD_SERVICE);
        if (clipboard == null) {
            Toast.makeText(this, "Clipboard tidak tersedia", Toast.LENGTH_SHORT).show();
            return;
        }
        try {
            clipboard.setPrimaryClip(ClipData.newPlainText("FtCube log", full));
            Toast.makeText(this, "Log lengkap disalin", Toast.LENGTH_SHORT).show();
        } catch (Throwable clipboardError) {
            // Never let clipboard/log collection kill the activity.
            Toast.makeText(this, "Gagal copy log", Toast.LENGTH_SHORT).show();
        }
    }

    private static String readOwnLogcat() {
        Process process = null;
        try {
            // Restrict to this app process so system/Tran logs cannot push the
            // native panic out of the tail window, and keep more lines.
            process = new ProcessBuilder(
                    "logcat", "-d", "--pid=" + android.os.Process.myPid(), "-t", "4000")
                    .redirectErrorStream(true)
                    .start();
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            try (InputStream in = process.getInputStream()) {
                in.transferTo(out);
            }
            if (!process.waitFor(2, TimeUnit.SECONDS)) {
                process.destroyForcibly();
            }
            return out.toString(StandardCharsets.UTF_8.name());
        } catch (Throwable error) {
            return "logcat unavailable:\n" + stackTraceToString(error);
        } finally {
            if (process != null) {
                process.destroyForcibly();
            }
        }
    }

    private static String stackTraceToString(Throwable throwable) {
        StringWriter stringWriter = new StringWriter();
        PrintWriter printWriter = new PrintWriter(stringWriter);
        throwable.printStackTrace(printWriter);
        printWriter.flush();
        return stringWriter.toString();
    }

    void updatePad(
            int buttons,
            int stickX,
            int stickY,
            int substickX,
            int substickY,
            int triggerLeft,
            int triggerRight) {
        if (emulatorThread != null) {
            nativeSetPad(
                    buttons,
                    stickX,
                    stickY,
                    substickX,
                    substickY,
                    triggerLeft,
                    triggerRight);
        }
    }

    @Override
    public void onBackPressed() {
        stopEmulator();
        finish();
    }

    @Override
    protected void onPause() {
        super.onPause();
        // Stop the native loop, but do NOT finish(). If nativeRun returns
        // after nativeStop, onEmulatorFinished must not bounce to MainActivity.
        stopEmulator();
    }

    @Override
    protected void onDestroy() {
        stopEmulator();
        if (discPfd != null) {
            try {
                discPfd.close();
            } catch (Exception ignored) {
            }
            discPfd = null;
        }
        super.onDestroy();
    }
}
