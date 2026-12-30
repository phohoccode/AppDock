import { useEffect, useState } from 'react';
import { desktopApi } from '../api/tauri';
import { useAppStore } from '../store/useAppStore';

const SUPPORTED_APK_EXT = /\.(apk|apks|xapk|apkm)$/i;

/**
 * Synchronizes document theme/effects classes and native Tauri window focus,
 * maximize, and drag-and-drop APK install events.
 */
export function useWindowChrome(): boolean {
  const theme = useAppStore((s) => s.theme);
  const fontScale = useAppStore((s) => s.fontScale);
  const reducedEffects = useAppStore((s) => s.reducedEffects);
  const windowFocused = useAppStore((s) => s.windowFocused);
  const [dragOverApk, setDragOverApk] = useState(false);

  // Resolve System / Light / Dark theme + font-scale + reduced-effects + inactive window state
  useEffect(() => {
    const root = document.documentElement;
    const mq =
      typeof window.matchMedia === 'function'
        ? window.matchMedia('(prefers-color-scheme: dark)')
        : null;

    const applyTheme = () => {
      const isDark = theme === 'dark' || (theme === 'system' && Boolean(mq?.matches));
      root.classList.toggle('dark', isDark);
      root.classList.toggle('reduced-effects', reducedEffects);
      root.classList.toggle('window-inactive', !windowFocused);
      root.dataset.fontScale = fontScale;
    };

    applyTheme();
    if (theme === 'system' && mq) {
      const onChange = () => applyTheme();
      mq.addEventListener('change', onChange);
      return () => mq.removeEventListener('change', onChange);
    }
    return undefined;
  }, [theme, fontScale, reducedEffects, windowFocused]);

  // Native window focus, maximize, and drag-drop listeners (cleaned up on unmount)
  useEffect(() => {
    let cancelled = false;
    const unlisteners: Array<() => void> = [];

    const setupWindowListeners = async () => {
      try {
        const initialMax = await desktopApi.window.isMaximized();
        if (!cancelled) useAppStore.getState().setWindowMaximized(initialMax);

        const uFocus = await desktopApi.window.onFocusChanged((focused) => {
          useAppStore.getState().setWindowFocused(focused);
        });
        if (cancelled) uFocus();
        else unlisteners.push(uFocus);

        const uResize = await desktopApi.window.onResized(() => {
          void desktopApi.window.isMaximized().then((m) => {
            if (!cancelled) useAppStore.getState().setWindowMaximized(m);
          });
        });
        if (cancelled) uResize();
        else unlisteners.push(uResize);

        const uDragDrop = await desktopApi.window.onDragDropEvent((ev) => {
          if (cancelled) return;
          if (ev.type === 'enter' || ev.type === 'over') {
            setDragOverApk(true);
            return;
          }
          setDragOverApk(false);
          if (ev.type !== 'drop') return;

          const validPaths = (ev.paths ?? []).filter((p) => SUPPORTED_APK_EXT.test(p));
          const store = useAppStore.getState();
          if (validPaths.length === 0) {
            store.pushToast({
              level: 'info',
              en: 'Drop .apk, .apks, .xapk, or .apkm files to install onto your device.',
              vi: 'Kéo thả tệp .apk, .apks, .xapk hoặc .apkm để cài lên điện thoại.',
            });
            return;
          }
          if (!store.activeDevice) {
            store.pushToast({
              level: 'error',
              en: 'Connect an Android device before installing APK packages.',
              vi: 'Vui lòng kết nối điện thoại Android trước khi cài gói APK.',
            });
            return;
          }
          if (store.apkInstall.running || store.batchProgress.running || store.loadingPackages) {
            store.pushToast({
              level: 'info',
              en: 'Another operation is currently running. Please wait until it finishes.',
              vi: 'Đang có thao tác khác chạy. Vui lòng đợi hoàn tất rồi thử lại.',
            });
            return;
          }
          void desktopApi
            .installApks({
              paths: validPaths,
              allowDowngrade: false,
              grantRuntimePermissions: false,
            })
            .catch((e) => {
              useAppStore.getState().pushToast({
                level: 'error',
                en: String(e),
                vi: String(e),
              });
            });
        });
        if (cancelled) uDragDrop();
        else unlisteners.push(uDragDrop);
      } catch {
        // Ignore gracefully in non-Tauri test environments
      }
    };

    void setupWindowListeners();
    return () => {
      cancelled = true;
      for (const u of unlisteners) u();
    };
  }, []);

  return dragOverApk;
}
