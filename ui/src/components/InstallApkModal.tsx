import { useEffect, useRef, useState } from 'react';
import { Download, Package, X } from 'lucide-react';
import { AnimatePresence, motion } from 'motion/react';
import { desktopApi } from '../api/tauri';
import { t } from '../lib/i18n';
import { INSTANT_TRANSITION, SPRING_SHEET, TRANSITION_FAST_FADE } from '../lib/motion';
import { useFocusTrap } from '../lib/useFocusTrap';
import { useAppStore } from '../store/useAppStore';
import { AppleButton, AppleCheckbox } from './AppleControls';

function fileBaseName(path: string): string {
  const parts = path.split(/[\\/]/);
  return parts[parts.length - 1] || path;
}

export function InstallApkModal() {
  const lang = useAppStore((s) => s.lang);
  const paths = useAppStore((s) => s.pendingApkInstallPaths);
  const setPaths = useAppStore((s) => s.setPendingApkInstallPaths);
  const activeDevice = useAppStore((s) => s.activeDevice);
  const activeUserId = useAppStore((s) => s.activeUserId);
  const reduced = useAppStore((s) => s.reducedEffects);
  const pushToast = useAppStore((s) => s.pushToast);

  // Explicit opt-in flags: NEVER enabled automatically.
  const [allowDowngrade, setAllowDowngrade] = useState(false);
  const [grantPermissions, setGrantPermissions] = useState(false);
  const [submitting, setSubmitting] = useState(false);

  const open = Boolean(paths && paths.length > 0);
  const sheetRef = useRef<HTMLDivElement>(null);
  useFocusTrap(sheetRef, open);

  useEffect(() => {
    if (!open) return;
    setAllowDowngrade(false);
    setGrantPermissions(false);
    setSubmitting(false);
  }, [open, paths]);

  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape' && !submitting) {
        e.preventDefault();
        setPaths(null);
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [open, submitting, setPaths]);

  const handleInstall = async () => {
    if (!paths || paths.length === 0 || submitting) return;
    setSubmitting(true);
    try {
      await desktopApi.installApks({
        paths,
        allowDowngrade,
        grantRuntimePermissions: grantPermissions,
      });
      setPaths(null);
    } catch (e) {
      setSubmitting(false);
      pushToast({ level: 'error', en: String(e), vi: String(e) });
    }
  };

  return (
    <AnimatePresence>
      {open && paths && (
        <div
          key="install-apk-dialog"
          role="dialog"
          aria-modal="true"
          aria-labelledby="install-apk-title"
          className="fixed inset-0 z-40 flex items-center justify-center p-4"
        >
          <motion.div
            initial={reduced ? false : { opacity: 0 }}
            animate={{ opacity: 1 }}
            exit={reduced ? undefined : { opacity: 0 }}
            transition={reduced ? INSTANT_TRANSITION : TRANSITION_FAST_FADE}
            onClick={() => !submitting && setPaths(null)}
            className="apple-scrim fixed inset-0"
          />

          <motion.div
            ref={sheetRef}
            tabIndex={-1}
            initial={reduced ? false : { opacity: 0, scale: 0.96, y: 10 }}
            animate={{ opacity: 1, scale: 1, y: 0 }}
            exit={reduced ? undefined : { opacity: 0, scale: 0.96, y: 8 }}
            transition={reduced ? INSTANT_TRANSITION : SPRING_SHEET}
            className="apple-glass-sheet relative z-10 w-full max-w-[520px] rounded-[var(--radius-sheet)] border p-5 focus:outline-none"
          >
            <h2 id="install-apk-title" className="type-title-2 text-[var(--text-primary)]">
              {t(lang, 'Install App (APK)', 'Cài đặt ứng dụng (APK)')}
            </h2>

            {activeDevice && (
              <p className="mt-1 type-footnote text-[var(--text-muted)]">
                {activeDevice.displayName} · {t(lang, 'Profile', 'Hồ sơ')} {activeUserId ?? 0}
              </p>
            )}

            <div className="mt-3 max-h-[160px] overflow-y-auto rounded-[var(--radius-panel)] bg-[var(--bg-surface)] border border-[var(--border)] p-3 flex flex-col gap-1.5">
              {paths.map((p) => (
                <div key={p} className="flex items-center gap-2 text-[13px] text-[var(--text-primary)]">
                  <Package size={14} className="text-[var(--accent)] shrink-0" />
                  <span className="truncate font-medium" title={p}>
                    {fileBaseName(p)}
                  </span>
                </div>
              ))}
            </div>

            <div className="mt-3.5 pt-3 border-t border-[var(--border)] flex flex-col gap-2.5 text-[13px]">
              <div className="type-footnote font-semibold text-[var(--text-muted)]">
                {t(lang, 'Optional Install Flags (off by default)', 'Tùy chọn cài đặt (mặc định tắt)')}
              </div>

              <AppleCheckbox
                align="start"
                checked={allowDowngrade}
                onChange={setAllowDowngrade}
                className="text-[var(--text-primary)]"
                label={t(
                  lang,
                  'Allow older version (only works if the app supports downgrading)',
                  'Cho phép cài bản cũ hơn (chỉ áp dụng nếu ứng dụng hỗ trợ)',
                )}
              />

              <AppleCheckbox
                align="start"
                checked={grantPermissions}
                onChange={setGrantPermissions}
                className="text-[var(--text-primary)]"
                label={t(
                  lang,
                  'Grant app permissions automatically',
                  'Tự động cấp các quyền cần thiết cho ứng dụng',
                )}
              />
            </div>

            <div className="mt-4 flex items-center justify-between gap-2">
              <AppleButton
                variant="secondary"
                disabled={submitting}
                icon={<X size={14} className="text-[var(--text-muted)]" />}
                onClick={() => setPaths(null)}
              >
                {t(lang, 'Cancel', 'Hủy')}
              </AppleButton>

              <AppleButton
                variant="primary"
                disabled={submitting}
                icon={<Download size={14} />}
                onClick={() => void handleInstall()}
              >
                {t(lang, 'Install Now', 'Cài đặt ngay')} ({paths.length})
              </AppleButton>
            </div>
          </motion.div>
        </div>
      )}
    </AnimatePresence>
  );
}
