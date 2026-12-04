package com.ftcube.app;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Paint;
import android.graphics.PointF;
import android.util.SparseArray;
import android.view.MotionEvent;
import android.view.View;

/**
 * Minimal on-screen GameCube pad. It is deliberately drawn with one View so it
 * works on top of a SurfaceView and can be used without importing a gamepad
 * library.
 */
final class GamepadView extends View {
    private static final int BTN_LEFT = 0x0001;
    private static final int BTN_RIGHT = 0x0002;
    private static final int BTN_DOWN = 0x0004;
    private static final int BTN_UP = 0x0008;
    private static final int BTN_Z = 0x0010;
    private static final int BTN_R = 0x0020;
    private static final int BTN_L = 0x0040;
    private static final int BTN_A = 0x0100;
    private static final int BTN_B = 0x0200;
    private static final int BTN_X = 0x0400;
    private static final int BTN_Y = 0x0800;
    private static final int BTN_START = 0x1000;

    private static final int CENTER = 128;

    private final Paint fill = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint stroke = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint label = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final SparseArray<PointF> pointers = new SparseArray<>();

    private int buttons;
    private int stickX = CENTER;
    private int stickY = CENTER;
    private int substickX = CENTER;
    private int substickY = CENTER;
    private int triggerLeft;
    private int triggerRight;

    private int joystickId = -1;
    private int cstickId = -1;

    private float joyCx;
    private float joyCy;
    private float joyR;
    private float cstickCx;
    private float cstickCy;
    private float cstickR;

    private float aX;
    private float aY;
    private float bX;
    private float bY;
    private float xX;
    private float xY;
    private float yX;
    private float yY;
    private float faceR;

    private float startX;
    private float startY;
    private float startR;

    private float lX;
    private float lY;
    private float lR;
    private float rX;
    private float rY;
    private float rR;
    private float zX;
    private float zY;
    private float zR;

    private float dpadX;
    private float dpadY;
    private float dpadR;
    private float dpadGap;

    GamepadView(Context context) {
        super(context);
        setFocusable(true);
        setFocusableInTouchMode(true);
        fill.setStyle(Paint.Style.FILL);
        stroke.setStyle(Paint.Style.STROKE);
        stroke.setStrokeWidth(3f);
        label.setColor(Color.WHITE);
        label.setTextAlign(Paint.Align.CENTER);
        label.setFakeBoldText(true);
    }

    @Override
    protected void onSizeChanged(int w, int h, int oldw, int oldh) {
        super.onSizeChanged(w, h, oldw, oldh);

        float min = Math.min(w, h);
        float margin = min * 0.06f;

        joyR = min * 0.14f;
        joyCx = margin + joyR;
        joyCy = h - margin - joyR;

        cstickR = min * 0.085f;
        cstickCx = w - margin - cstickR;
        cstickCy = h * 0.36f;

        faceR = min * 0.052f;
        aX = w - margin - faceR * 2.0f;
        aY = h * 0.70f;
        bX = aX - faceR * 2.15f;
        bY = aY - faceR * 1.55f;
        xX = bX;
        xY = aY + faceR * 1.55f;
        yX = bX - faceR * 2.15f;
        yY = aY;

        startR = min * 0.040f;
        startX = w * 0.50f;
        startY = h - margin - startR;

        lR = min * 0.060f;
        lX = margin + lR;
        lY = margin + lR;
        rR = lR;
        rX = w - margin - rR;
        rY = lY;

        zR = min * 0.040f;
        zX = rX - rR - zR - min * 0.025f;
        zY = lY;

        dpadR = min * 0.034f;
        dpadX = joyCx;
        dpadY = h * 0.38f;
        dpadGap = min * 0.055f;

        label.setTextSize(faceR * 0.85f);
    }

    @Override
    protected void onDraw(Canvas canvas) {
        super.onDraw(canvas);

        // Left analog stick.
        drawRing(canvas, joyCx, joyCy, joyR, false);
        float jx = joyCx + (stickX - CENTER) / 127.0f * joyR * 0.72f;
        float jy = joyCy + (stickY - CENTER) / 127.0f * joyR * 0.72f;
        fill.setColor(0xAAE8EEF9);
        canvas.drawCircle(jx, jy, joyR * 0.42f, fill);
        stroke.setColor(0xCCFFFFFF);
        canvas.drawCircle(jx, jy, joyR * 0.42f, stroke);
        drawLabel(canvas, "STICK", joyCx, joyCy + joyR + label.getTextSize());

        // C stick.
        drawRing(canvas, cstickCx, cstickCy, cstickR, false);
        float cx = cstickCx + (substickX - CENTER) / 127.0f * cstickR * 0.72f;
        float cy = cstickCy + (substickY - CENTER) / 127.0f * cstickR * 0.72f;
        fill.setColor(0xAAE8EEF9);
        canvas.drawCircle(cx, cy, cstickR * 0.42f, fill);
        drawLabel(canvas, "C", cstickCx, cstickCy + cstickR + label.getTextSize());

        // Face buttons.
        drawButton(canvas, aX, aY, faceR, "A", (buttons & BTN_A) != 0);
        drawButton(canvas, bX, bY, faceR, "B", (buttons & BTN_B) != 0);
        drawButton(canvas, xX, xY, faceR, "X", (buttons & BTN_X) != 0);
        drawButton(canvas, yX, yY, faceR, "Y", (buttons & BTN_Y) != 0);

        // Start.
        drawButton(canvas, startX, startY, startR, "START", (buttons & BTN_START) != 0);

        // Shoulder buttons and Z.
        drawButton(canvas, lX, lY, lR, "L", (buttons & BTN_L) != 0);
        drawButton(canvas, rX, rY, rR, "R", (buttons & BTN_R) != 0);
        drawButton(canvas, zX, zY, zR, "Z", (buttons & BTN_Z) != 0);

        // D-pad.
        drawButton(canvas, dpadX, dpadY - dpadGap, dpadR, "\u25B2", (buttons & BTN_UP) != 0);
        drawButton(canvas, dpadX, dpadY + dpadGap, dpadR, "\u25BC", (buttons & BTN_DOWN) != 0);
        drawButton(canvas, dpadX - dpadGap, dpadY, dpadR, "\u25C0", (buttons & BTN_LEFT) != 0);
        drawButton(canvas, dpadX + dpadGap, dpadY, dpadR, "\u25B6", (buttons & BTN_RIGHT) != 0);
    }

    private void drawRing(Canvas canvas, float cx, float cy, float radius, boolean pressed) {
        fill.setColor(pressed ? 0x664F8CFF : 0x33000000);
        canvas.drawCircle(cx, cy, radius, fill);
        stroke.setColor(0x77FFFFFF);
        canvas.drawCircle(cx, cy, radius, stroke);
    }

    private void drawButton(Canvas canvas, float cx, float cy, float radius, String text, boolean pressed) {
        fill.setColor(pressed ? 0xCC4F8CFF : 0x55000000);
        canvas.drawCircle(cx, cy, radius, fill);
        stroke.setColor(pressed ? 0xFFFFFFFF : 0x99FFFFFF);
        canvas.drawCircle(cx, cy, radius, stroke);
        float size = Math.min(radius * 0.95f, label.getTextSize() * 0.95f);
        label.setTextSize(size);
        drawLabel(canvas, text, cx, cy);
    }

    private void drawLabel(Canvas canvas, String text, float cx, float cy) {
        Paint.FontMetrics metrics = label.getFontMetrics();
        float baseline = cy - (metrics.ascent + metrics.descent) * 0.5f;
        canvas.drawText(text, cx, baseline, label);
    }

    @Override
    public boolean onTouchEvent(MotionEvent event) {
        int action = event.getActionMasked();
        switch (action) {
            case MotionEvent.ACTION_DOWN:
            case MotionEvent.ACTION_POINTER_DOWN: {
                int index = event.getActionIndex();
                int id = event.getPointerId(index);
                pointers.put(id, new PointF(event.getX(index), event.getY(index)));
                if (joystickId < 0 && hit(event.getX(index), event.getY(index), joyCx, joyCy, joyR * 1.6f)) {
                    joystickId = id;
                } else if (cstickId < 0 && hit(event.getX(index), event.getY(index), cstickCx, cstickCy, cstickR * 1.8f)) {
                    cstickId = id;
                }
                break;
            }
            case MotionEvent.ACTION_MOVE: {
                for (int i = 0; i < event.getPointerCount(); i++) {
                    int id = event.getPointerId(i);
                    PointF point = pointers.get(id);
                    if (point == null) {
                        point = new PointF();
                        pointers.put(id, point);
                    }
                    point.set(event.getX(i), event.getY(i));
                }
                break;
            }
            case MotionEvent.ACTION_POINTER_UP: {
                int index = event.getActionIndex();
                releasePointer(event.getPointerId(index));
                break;
            }
            case MotionEvent.ACTION_UP:
            case MotionEvent.ACTION_CANCEL: {
                pointers.clear();
                joystickId = -1;
                cstickId = -1;
                break;
            }
            default:
                break;
        }

        recompute();
        invalidate();
        return true;
    }

    private void releasePointer(int id) {
        pointers.remove(id);
        if (id == joystickId) {
            joystickId = -1;
        }
        if (id == cstickId) {
            cstickId = -1;
        }
    }

    private void recompute() {
        buttons = 0;
        stickX = CENTER;
        stickY = CENTER;
        substickX = CENTER;
        substickY = CENTER;
        triggerLeft = 0;
        triggerRight = 0;

        if (joystickId >= 0) {
            PointF point = pointers.get(joystickId);
            if (point == null) {
                joystickId = -1;
            } else {
                stickX = axis(point.x - joyCx, joyR);
                stickY = axis(point.y - joyCy, joyR);
            }
        }

        if (cstickId >= 0) {
            PointF point = pointers.get(cstickId);
            if (point == null) {
                cstickId = -1;
            } else {
                substickX = axis(point.x - cstickCx, cstickR);
                substickY = axis(point.y - cstickCy, cstickR);
            }
        }

        for (int i = 0; i < pointers.size(); i++) {
            PointF point = pointers.valueAt(i);
            int id = pointers.keyAt(i);
            if (id == joystickId || id == cstickId) {
                continue;
            }
            if (hit(point.x, point.y, aX, aY, faceR)) buttons |= BTN_A;
            if (hit(point.x, point.y, bX, bY, faceR)) buttons |= BTN_B;
            if (hit(point.x, point.y, xX, xY, faceR)) buttons |= BTN_X;
            if (hit(point.x, point.y, yX, yY, faceR)) buttons |= BTN_Y;
            if (hit(point.x, point.y, startX, startY, startR)) buttons |= BTN_START;
            if (hit(point.x, point.y, lX, lY, lR)) {
                buttons |= BTN_L;
                triggerLeft = 255;
            }
            if (hit(point.x, point.y, rX, rY, rR)) {
                buttons |= BTN_R;
                triggerRight = 255;
            }
            if (hit(point.x, point.y, zX, zY, zR)) buttons |= BTN_Z;
            if (hit(point.x, point.y, dpadX, dpadY - dpadGap, dpadR)) buttons |= BTN_UP;
            if (hit(point.x, point.y, dpadX, dpadY + dpadGap, dpadR)) buttons |= BTN_DOWN;
            if (hit(point.x, point.y, dpadX - dpadGap, dpadY, dpadR)) buttons |= BTN_LEFT;
            if (hit(point.x, point.y, dpadX + dpadGap, dpadY, dpadR)) buttons |= BTN_RIGHT;
        }

        ((GameActivity) getContext()).updatePad(
                buttons,
                stickX,
                stickY,
                substickX,
                substickY,
                triggerLeft,
                triggerRight);
    }

    private static int axis(float delta, float radius) {
        float value = delta / Math.max(radius, 1f);
        value = Math.max(-1f, Math.min(1f, value));
        return (int) Math.round(CENTER + value * 127.0f);
    }

    private static boolean hit(float x, float y, float cx, float cy, float radius) {
        float dx = x - cx;
        float dy = y - cy;
        return dx * dx + dy * dy <= radius * radius;
    }
}
