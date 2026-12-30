import { useEffect, useState } from 'react';
import { AnimatePresence, motion } from 'motion/react';
import { AlertTriangle, ArrowDownCircle, ArrowUpCircle, PackageCheck, RefreshCw, X } from 'lucide-react';
import { desktopApi } from '../api/tauri';
import { formatBytes, t } from '../lib/i18n';
import {
  INSTANT_TRANSITION,
  MODAL_ANIMATE,
  MODAL_EXIT,
  MODAL_INITIAL,
  SPRING_SHEET,
  TRANSITION_FAST_FADE,
} from '../lib/motion';
import { useAppStore } from '../store/useAppStore';
import { AppleButton } from './AppleControls';

function formatVersionName(versionName: string | null, versionCode: number | null, lang: 'en' | 'vi'): string {
  if (versionName) {
    return /^\d/.test(versionName) ? `v${versionName}` : versionName;
  }
  if (versionCode !== null) {
    return `${t(lang, 'Build', 'Mã bản')} ${versionCode}`;
  }
  return t(lang, 'Unknown version', 'Không rõ phiên bản');
}

export function ApkInstallConfirmModal() {
  const lang = useAppStore((s) => s.lang);
  const reducedEffects = useAppStore((s) => s.reducedEffects);
  const pending = useAppStore((s) => s.pendingApkInstall);
  const setPending = useAppStore((s) => s.setPendingApkInstall);
  const pushToast = useAppStore((s) => s.pushToast);

  const [submitting, setSubmitting] = useState(false);

  useEffect(() => {
    if (!pending) return;
    setSubmitting(false);
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape' && !submitting) {
        setPending(null);
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [pending, setPending, submitting]);

  const handleConfirm = async () => {
    if (!pending || submitting) return;
    setSubmitting(true);
    const targetPaths = pending.paths;
    const allowDowngrade = pending.comparison === 'downgrade';
    try {
      setPending(null);
      await desktopApi.installApks({
        paths: targetPaths,
        allowDowngrade,
        grantRuntimePermissions: false,
      });
    } catch (e) {
      pushToast({ level: 'error', en: String(e), vi: String(e) });
    } finally {
      setSubmitting(false);
    }
  };

  const displayName =
    pending?.installedLabel || pending?.appLabel || pending?.packageId || pending?.sourceLabel || 'APK';
  const isUpgrade = pending?.comparison === 'upgrade';
  const isDowngrade = pending?.comparison === 'downgrade';
  const isReinstall = pending?.comparison === 'reinstall';

  const title = isUpgrade
    ? t(lang, 'Update existing app?', 'Cập nhật ứng dụng đã có?')
    : isDowngrade
      ? t(lang, 'Older version than installed', 'Phiên bản cũ hơn bản đang cài')
      : t(lang, 'App is already installed', 'Ứng dụng đã được cài trên máy');

  const confirmLabel = isUpgrade
    ? t(lang, 'Update', 'Cập nhật')
    : isDowngrade
      ? t(lang, 'Try downgrade', 'Thử hạ phiên bản')
      : t(lang, 'Reinstall', 'Cài lại');

  return (
    <AnimatePresence>
      {pending && (
        <motion.div
          key="apk-install-confirm-overlay"
          initial={reducedEffects ? false : { opacity: 0 }}
          animate={{ opacity: 1 }}
          exit={reducedEffects ? undefined : { opacity: 0 }}
          transition={reducedEffects ? INSTANT_TRANSITION : TRANSITION_FAST_FADE}
          onClick={() => {
            if (!submitting) setPending(null);
          }}
          className="fixed inset-0 z-50 flex items-center justify-center bg-black/35 backdrop-blur-[3px] p-4"
        >
          <motion.div
            role="dialog"
            aria-modal="true"
            aria-labelledby="apk-confirm-title"
            initial={reducedEffects ? false : MODAL_INITIAL}
            animate={MODAL_ANIMATE}
            exit={reducedEffects ? undefined : MODAL_EXIT}
            transition={reducedEffects ? INSTANT_TRANSITION : SPRING_SHEET}
            onClick={(e) => e.stopPropagation()}
            className="w-full max-w-[460px] rounded-[var(--radius-sheet)] bg-[var(--bg-card)] border border-[var(--border)] shadow-xl overflow-hidden"
          >
            {/* Header */}
            <div className="px-5 pt-5 pb-3 flex items-start justify-between gap-3">
              <div className="flex items-start gap-3 min-w-0">
                <div
                  className={`mt-0.5 w-9 h-9 rounded-full flex items-center justify-center shrink-0 ${
                    isDowngrade
                      ? 'bg-[var(--warning-soft)] text-[var(--warning)]'
                      : isUpgrade
                        ? 'bg-[var(--accent-soft)] text-[var(--accent-text)]'
                        : 'bg-[var(--bg-control)] text-[var(--text-secondary)]'
                  }`}
                >
                  {isDowngrade ? (
                    <ArrowDownCircle size={18} />
                  ) : isUpgrade ? (
                    <ArrowUpCircle size={18} />
                  ) : (
                    <PackageCheck size={18} />
                  )}
                </div>
                <div className="min-w-0">
                  <h2 id="apk-confirm-title" className="type-title-2 text-[var(--text-primary)]">
                    {title}
                  </h2>
                  <p className="type-footnote text-[var(--text-secondary)] mt-0.5 truncate">
                    {displayName}
                    {pending.packageId && displayName !== pending.packageId ? (
                      <span className="font-mono-code text-[var(--text-muted)]">
                        {' '}· {pending.packageId}
                      </span>
                    ) : null}
                  </p>
                </div>
              </div>
              <button
                type="button"
                aria-label={t(lang, 'Close', 'Đóng')}
                disabled={submitting}
                onClick={() => setPending(null)}
                className="p-1.5 rounded-full text-[var(--text-muted)] hover:text-[var(--text-primary)] hover:bg-[var(--bg-control-hover)] transition-colors cursor-pointer"
              >
                <X size={16} />
              </button>
            </div>

            {/* Body */}
            <div className="px-5 pb-4 space-y-3">
              {/* File info */}
              <div className="text-[12px] text-[var(--text-secondary)] flex items-center justify-between gap-2 px-3 py-2 rounded-[var(--radius-inner)] bg-[var(--bg-surface)] border border-[var(--border)]">
                <span className="truncate font-medium text-[var(--text-primary)]" title={pending.sourceLabel}>
                  {pending.sourceLabel}
                </span>
                <span className="shrink-0 tabular-nums text-[var(--text-muted)]">
                  {formatBytes(pending.totalBytes)}
                  {pending.splitCount > 1
                    ? ` · ${pending.splitCount} ${t(lang, 'splits', 'tệp')}`
                    : ''}
                </span>
              </div>

              {/* Side-by-side version comparison */}
              <div className="grid grid-cols-2 gap-2.5">
                <div className="rounded-[var(--radius-inner)] border border-[var(--border)] bg-[var(--bg-surface)] p-3">
                  <div className="text-[11px] font-semibold uppercase tracking-wide text-[var(--text-muted)] flex items-center justify-between gap-1">
                    <span>{t(lang, 'Installed on device', 'Đang cài trên máy')}</span>
                    {pending.installedState === 'disabled' && (
                      <span className="px-1.5 py-0.5 rounded bg-[var(--warning-soft)] text-[var(--warning)] normal-case tracking-normal font-medium">
                        {t(lang, 'Disabled', 'Đang tắt')}
                      </span>
                    )}
                  </div>
                  <div className="mt-1 text-[13px] font-semibold text-[var(--text-primary)] tabular-nums break-words">
                    {formatVersionName(pending.installedVersionName, pending.installedVersionCode, lang)}
                  </div>
                  {pending.installedVersionName && pending.installedVersionCode !== null && (
                    <div className="mt-0.5 text-[11.5px] text-[var(--text-muted)] tabular-nums whitespace-nowrap">
                      {t(lang, 'Build', 'Mã bản')} {pending.installedVersionCode}
                    </div>
                  )}
                </div>

                <div
                  className={`rounded-[var(--radius-inner)] border p-3 ${
                    isDowngrade
                      ? 'border-[var(--warning-border)] bg-[var(--warning-soft)]'
                      : isUpgrade
                        ? 'border-[var(--accent-border)] bg-[var(--accent-soft)]'
                        : 'border-[var(--border)] bg-[var(--bg-surface)]'
                  }`}
                >
                  <div className="text-[11px] font-semibold uppercase tracking-wide text-[var(--text-muted)]">
                    {t(lang, 'In APK file', 'Trong tệp APK')}
                  </div>
                  <div className="mt-1 text-[13px] font-semibold text-[var(--text-primary)] tabular-nums break-words">
                    {formatVersionName(pending.apkVersionName, pending.apkVersionCode, lang)}
                  </div>
                  {pending.apkVersionName && pending.apkVersionCode !== null && (
                    <div className="mt-0.5 text-[11.5px] text-[var(--text-muted)] tabular-nums whitespace-nowrap">
                      {t(lang, 'Build', 'Mã bản')} {pending.apkVersionCode}
                    </div>
                  )}
                </div>
              </div>

              {/* Contextual guidance */}
              {isDowngrade ? (
                <div className="rounded-[var(--radius-inner)] border border-[var(--warning-border)] bg-[var(--warning-soft)] px-3.5 py-2.5 flex items-start gap-2.5 text-[12.5px] text-[var(--warning)] leading-relaxed">
                  <AlertTriangle size={16} className="shrink-0 mt-0.5" />
                  <span>
                    {t(
                      lang,
                      'Android normally blocks downgrading regular apps. If installation fails, uninstall the current version first (which removes its app data).',
                      'Android thường chặn hạ phiên bản với ứng dụng thông thường. Nếu cài thất bại, bạn cần gỡ bản hiện tại trước (sẽ mất dữ liệu của ứng dụng này).',
                    )}
                  </span>
                </div>
              ) : isUpgrade ? (
                <p className="text-[12.5px] text-[var(--text-secondary)] leading-relaxed">
                  {t(
                    lang,
                    'Existing app data and logins will be kept if the APK signature matches the installed version.',
                    'Dữ liệu và đăng nhập hiện có sẽ được giữ nguyên nếu tệp APK cùng chữ ký với bản đang cài trên máy.',
                  )}
                </p>
              ) : isReinstall ? (
                <p className="text-[12.5px] text-[var(--text-secondary)] leading-relaxed">
                  {t(
                    lang,
                    'This APK has the exact same version as the one already on your device. Reinstalling keeps your existing data if the signature matches.',
                    'Tệp APK này trùng khớp phiên bản đang có trên máy. Cài lại sẽ giữ nguyên dữ liệu nếu cùng chữ ký.',
                  )}
                </p>
              ) : (
                <p className="text-[12.5px] text-[var(--text-secondary)] leading-relaxed">
                  {t(
                    lang,
                    'This app is already installed on your device. Continuing will install over it while keeping data if compatible.',
                    'Ứng dụng này đã có trên máy. Tiếp tục sẽ cài đè lên bản hiện tại và giữ dữ liệu nếu tương thích.',
                  )}
                </p>
              )}
            </div>

            {/* Footer */}
            <div className="px-5 py-3.5 border-t border-[var(--hairline)] bg-[var(--bg-surface)] flex items-center justify-end gap-2">
              <AppleButton
                variant="secondary"
                size="default"
                disabled={submitting}
                onClick={() => setPending(null)}
              >
                {t(lang, 'Cancel', 'Hủy')}
              </AppleButton>
              <AppleButton
                variant={isDowngrade ? 'danger' : 'primary'}
                size="default"
                loading={submitting}
                icon={
                  isDowngrade ? (
                    <ArrowDownCircle size={14} />
                  ) : isUpgrade ? (
                    <ArrowUpCircle size={14} />
                  ) : (
                    <RefreshCw size={14} />
                  )
                }
                onClick={() => void handleConfirm()}
              >
                {confirmLabel}
              </AppleButton>
            </div>
          </motion.div>
        </motion.div>
      )}
    </AnimatePresence>
  );
}
