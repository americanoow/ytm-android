package io.github.grapedjuice.ytmrs;

import android.app.Activity;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Context;
import android.content.Intent;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.BitmapShader;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.LinearGradient;
import android.graphics.Matrix;
import android.graphics.Paint;
import android.graphics.RectF;
import android.graphics.Shader;
import android.graphics.Typeface;
import android.net.Uri;
import android.text.Layout;
import android.text.StaticLayout;
import android.text.TextPaint;
import android.text.TextUtils;
import android.util.Log;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.URL;

/** A song as a picture the shape of a story, sent on through the system's sheet: Instagram,
    WhatsApp and the rest offer their stories there. */
final class StoryShare {
    private static final int WIDTH = 1080;
    private static final int HEIGHT = 1920;
    private static final int COVER = 800;

    private StoryShare() {}

    static void share(Activity activity, String title, String artist, String cover, String link) {
        new Thread(() -> {
            File file = new File(folder(activity), "story.png");
            Bitmap art = fetch(cover);
            try {
                file.getParentFile().mkdirs();
                try (OutputStream out = new FileOutputStream(file)) {
                    draw(art, title, artist, activity.getString(R.string.app_name)).compress(Bitmap.CompressFormat.PNG, 100, out);
                }
            } catch (IOException | RuntimeException e) {
                Log.w("ytm-rs", "couldn't make the story", e);
                return;
            }
            // A new address each time, or an app could show the last song's picture again.
            Uri picture = StoryProvider.address(activity, System.currentTimeMillis());
            activity.runOnUiThread(() -> {
                // A picture can't hold a link: copied, it goes in the story's link sticker.
                activity.getSystemService(ClipboardManager.class).setPrimaryClip(ClipData.newPlainText(title, link));
                Intent send = new Intent(Intent.ACTION_SEND).setType("image/png").putExtra(Intent.EXTRA_STREAM, picture).putExtra(Intent.EXTRA_TEXT, link);
                send.setClipData(ClipData.newRawUri(null, picture));
                send.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
                activity.startActivity(Intent.createChooser(send, null));
            });
        }, "story").start();
    }

    static File folder(Context context) {
        return new File(context.getCacheDir(), "story");
    }

    /** The cover, null when it can't be had: the story then goes without. */
    private static Bitmap fetch(String address) {
        if (address.isEmpty()) {
            return null;
        }
        HttpURLConnection connection = null;
        try {
            connection = (HttpURLConnection) new URL(address).openConnection();
            connection.setConnectTimeout(8000);
            connection.setReadTimeout(8000);
            try (InputStream in = connection.getInputStream()) {
                return BitmapFactory.decodeStream(in);
            }
        } catch (IOException | RuntimeException e) {
            Log.w("ytm-rs", "no cover for the story", e);
            return null;
        } finally {
            if (connection != null) {
                connection.disconnect();
            }
        }
    }

    private static Bitmap draw(Bitmap art, String title, String artist, String app) {
        Bitmap story = Bitmap.createBitmap(WIDTH, HEIGHT, Bitmap.Config.ARGB_8888);
        Canvas canvas = new Canvas(story);
        Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG | Paint.FILTER_BITMAP_FLAG);
        canvas.drawColor(Color.rgb(24, 24, 28));
        float top = 400;
        RectF sleeve = new RectF((WIDTH - COVER) / 2f, top, (WIDTH + COVER) / 2f, top + COVER);
        if (art != null) {
            // The cover blurred over the whole of it.
            Bitmap soft = soften(Bitmap.createScaledBitmap(square(art), 96, 96, true));
            canvas.drawBitmap(soft, null, new RectF((WIDTH - HEIGHT) / 2f, 0, (WIDTH + HEIGHT) / 2f, HEIGHT), paint);
        }
        // Darker toward the foot, so white text reads on any cover.
        Paint shade = new Paint();
        shade.setShader(new LinearGradient(0, 0, 0, HEIGHT, Color.argb(90, 0, 0, 0), Color.argb(190, 0, 0, 0), Shader.TileMode.CLAMP));
        canvas.drawRect(0, 0, WIDTH, HEIGHT, shade);

        Paint shadow = new Paint(Paint.ANTI_ALIAS_FLAG);
        shadow.setColor(Color.rgb(40, 40, 46));
        shadow.setShadowLayer(60, 0, 24, Color.argb(150, 0, 0, 0));
        canvas.drawRoundRect(sleeve, 36, 36, shadow);
        if (art != null) {
            Bitmap cover = square(art);
            BitmapShader shader = new BitmapShader(cover, Shader.TileMode.CLAMP, Shader.TileMode.CLAMP);
            Matrix fit = new Matrix();
            float scale = COVER / (float) cover.getWidth();
            fit.setScale(scale, scale);
            fit.postTranslate(sleeve.left, sleeve.top);
            shader.setLocalMatrix(fit);
            paint.setShader(shader);
            canvas.drawRoundRect(sleeve, 36, 36, paint);
        }

        float y = sleeve.bottom + 80;
        y += text(canvas, title, 68, Typeface.create("sans-serif", Typeface.BOLD), Color.WHITE, y, 2) + 16;
        text(canvas, artist, 48, Typeface.create("sans-serif", Typeface.NORMAL), Color.argb(210, 255, 255, 255), y, 1);
        text(canvas, app, 36, Typeface.create("sans-serif-medium", Typeface.NORMAL), Color.argb(150, 255, 255, 255), HEIGHT - 270, 1);
        return story;
    }

    /** A small picture blurred: each pixel the mean of those around it, three times over. */
    private static Bitmap soften(Bitmap art) {
        int w = art.getWidth(), h = art.getHeight(), reach = 9;
        int[] from = new int[w * h], to = new int[w * h];
        art.getPixels(from, 0, w, 0, 0, w, h);
        for (int pass = 0; pass < 6; pass++) {
            boolean across = pass % 2 == 0;
            for (int y = 0; y < h; y++) {
                for (int x = 0; x < w; x++) {
                    int r = 0, g = 0, b = 0;
                    for (int d = -reach; d <= reach; d++) {
                        int px = across ? Math.max(0, Math.min(w - 1, x + d)) : x;
                        int py = across ? y : Math.max(0, Math.min(h - 1, y + d));
                        int c = from[py * w + px];
                        r += Color.red(c);
                        g += Color.green(c);
                        b += Color.blue(c);
                    }
                    int n = 2 * reach + 1;
                    to[y * w + x] = Color.rgb(r / n, g / n, b / n);
                }
            }
            int[] swap = from;
            from = to;
            to = swap;
        }
        return Bitmap.createBitmap(from, w, h, Bitmap.Config.ARGB_8888);
    }

    /** The middle of a picture: a video's is wide. */
    private static Bitmap square(Bitmap art) {
        int side = Math.min(art.getWidth(), art.getHeight());
        return Bitmap.createBitmap(art, (art.getWidth() - side) / 2, (art.getHeight() - side) / 2, side, side);
    }

    /** Centered text at `y`, as tall as it returns. */
    private static int text(Canvas canvas, String text, float size, Typeface face, int color, float y, int lines) {
        TextPaint paint = new TextPaint(Paint.ANTI_ALIAS_FLAG);
        paint.setTextSize(size);
        paint.setTypeface(face);
        paint.setColor(color);
        StaticLayout layout = StaticLayout.Builder.obtain(text, 0, text.length(), paint, WIDTH - 200)
                .setAlignment(Layout.Alignment.ALIGN_CENTER)
                .setMaxLines(lines)
                .setEllipsize(TextUtils.TruncateAt.END)
                .build();
        canvas.save();
        canvas.translate(100, y);
        layout.draw(canvas);
        canvas.restore();
        return layout.getHeight();
    }
}
