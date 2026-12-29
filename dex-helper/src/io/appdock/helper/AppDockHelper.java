// SPDX-License-Identifier: MIT OR Apache-2.0
//
// AppDock Read-Only On-Device Metadata & Icon Helper
//
// - Strictly READ-ONLY: zero package mutations, zero generic shell execution,
//   zero persistent background daemon, zero network/telemetry access.
// - Invoked on demand via Android `app_process` from `/data/local/tmp/appdock-helper.dex`
//   and exits immediately after printing a single versioned JSON line (protocol_version = 1).
// - Uses Android SDK public PackageManager & Drawable APIs (including AdaptiveIconDrawable
//   and VectorDrawable rendering onto a bounded 64x64 ARGB_8888 Bitmap).

package io.appdock.helper;

import android.content.Context;
import android.content.pm.ApplicationInfo;
import android.content.pm.PackageInfo;
import android.content.pm.PackageManager;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.drawable.Drawable;
import android.os.Looper;
import android.util.Base64;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.util.ArrayList;
import java.util.List;

public final class AppDockHelper {
    private static final int PROTOCOL_VERSION = 1;
    private static final int ICON_PX = 64;
    private static final int MAX_PACKAGES_PER_CALL = 100;

    private AppDockHelper() {}

    public static void main(String[] args) {
        if (args.length < 2) {
            emitError("Usage: AppDockHelper <meta|icon> <userId> <pkg1> [pkg2 ...]");
            return;
        }
        String mode = args[0];
        if (!"meta".equals(mode) && !"icon".equals(mode)) {
            emitError("Unsupported read-only command");
            return;
        }
        int userId;
        try {
            userId = Integer.parseInt(args[1]);
        } catch (NumberFormatException e) {
            emitError("Invalid userId");
            return;
        }
        int limit = Math.min(args.length - 2, MAX_PACKAGES_PER_CALL);
        List<String> packages = new ArrayList<>(Math.max(0, limit));
        for (int i = 0; i < limit; i++) {
            String pkg = args[i + 2];
            if (isValidPackageName(pkg)) {
                packages.add(pkg);
            }
        }

        try {
            if (Looper.myLooper() == null) {
                Looper.prepareMainLooper();
            }
            Context ctx = resolveSystemContext();
            if (ctx == null) {
                emitError("System context unavailable on this Android build");
                return;
            }
            PackageManager pm = ctx.getPackageManager();
            StringBuilder out = new StringBuilder(4096);
            out.append("{\"protocolVersion\":").append(PROTOCOL_VERSION)
               .append(",\"userId\":").append(userId)
               .append(",\"items\":[");

            boolean first = true;
            for (String pkg : packages) {
                if (!first) out.append(',');
                first = false;
                try {
                    PackageInfo pi = pm.getPackageInfo(pkg, 0);
                    ApplicationInfo ai = pi.applicationInfo;
                    CharSequence labelCs = ai != null ? pm.getApplicationLabel(ai) : pkg;
                    String label = labelCs != null ? labelCs.toString() : pkg;
                    long apkBytes = (ai != null && ai.sourceDir != null)
                            ? new File(ai.sourceDir).length() : 0L;
                    String iconB64 = "";
                    if ("icon".equals(mode) && ai != null) {
                        Drawable d = pm.getApplicationIcon(ai);
                        iconB64 = renderDrawablePngBase64(d);
                    }
                    out.append("{\"packageId\":\"").append(jsonEsc(pkg))
                       .append("\",\"label\":\"").append(jsonEsc(label))
                       .append("\",\"versionName\":\"").append(jsonEsc(pi.versionName == null ? "" : pi.versionName))
                       .append("\",\"apkBytes\":").append(apkBytes)
                       .append(",\"iconPngBase64\":\"").append(iconB64)
                       .append("\"}");
                } catch (Throwable ignored) {
                    out.append("{\"packageId\":\"").append(jsonEsc(pkg))
                       .append("\",\"error\":\"not_found\"}");
                }
            }
            out.append("]}");
            System.out.println(out.toString());
        } catch (Throwable t) {
            emitError("Helper execution failed: " + t.getClass().getSimpleName());
        }
    }

    private static Context resolveSystemContext() {
        try {
            Class<?> atClass = Class.forName("android.app.ActivityThread");
            Object at = atClass.getMethod("systemMain").invoke(null);
            return (Context) atClass.getMethod("getSystemContext").invoke(at);
        } catch (Throwable ignored) {
            return null;
        }
    }

    private static String renderDrawablePngBase64(Drawable drawable) {
        if (drawable == null) return "";
        Bitmap bmp = Bitmap.createBitmap(ICON_PX, ICON_PX, Bitmap.Config.ARGB_8888);
        try {
            Canvas canvas = new Canvas(bmp);
            drawable.setBounds(0, 0, ICON_PX, ICON_PX);
            drawable.draw(canvas);
            ByteArrayOutputStream baos = new ByteArrayOutputStream(4096);
            bmp.compress(Bitmap.CompressFormat.PNG, 90, baos);
            return Base64.encodeToString(baos.toByteArray(), Base64.NO_WRAP);
        } finally {
            bmp.recycle();
        }
    }

    private static boolean isValidPackageName(String pkg) {
        if (pkg == null || pkg.isEmpty() || pkg.length() > 256) return false;
        for (int i = 0; i < pkg.length(); i++) {
            char c = pkg.charAt(i);
            boolean ok = (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z')
                    || (c >= '0' && c <= '9') || c == '.' || c == '_' || c == '-';
            if (!ok) return false;
        }
        return true;
    }

    private static String jsonEsc(String s) {
        StringBuilder sb = new StringBuilder(s.length() + 8);
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            if (c == '"') sb.append("\\\"");
            else if (c == '\\') sb.append("\\\\");
            else if (c == '\n') sb.append("\\n");
            else if (c == '\r') sb.append("\\r");
            else if (c == '\t') sb.append("\\t");
            else if (c < 0x20) sb.append(' ');
            else sb.append(c);
        }
        return sb.toString();
    }

    private static void emitError(String message) {
        System.out.println("{\"protocolVersion\":" + PROTOCOL_VERSION
                + ",\"error\":\"" + jsonEsc(message) + "\"}");
    }
}
