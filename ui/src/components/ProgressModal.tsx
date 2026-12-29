import { useRef } from 'react';
import { Loader2, X } from 'lucide-react';
import { AnimatePresence, motion } from 'motion/react';
import { desktopApi } from '../api/tauri';
import { progressVerb, t } from '../lib/i18n';
import {
  INSTANT_TRANSITION,
  SPRING_GENTLE,
  SPRING_SHEET,
  TRANSITION_FAST_FADE,
} from '../lib/motion';
import { useFocusTrap } from '../lib/useFocusTrap';
import { useAppStore } from '../store/useAppStore';
import { AppIcon } from './AppIcon';
import { AppleButton, PillBadge } from './AppleControls';

export function ProgressModal() {
  const lang = useAppStore((s) => s.lang);
  const bp = useAppStore((s) => s.batchProgress);
  const apkInstall = useAppStore((s) => s.apkInstall);
  const apkInstallCancelRequested = useAppStore((s) => s.apkInstallCancelRequested);
  const setApkInstallCancelRequested = useAppStore((s) => s.setApkInstallCancelRequested);
  const iconStates = useAppStore((s) => s.iconStates);
  const setCancelRequested = useAppStore((s) => s.setCancelRequested);
  const reduced = useAppStore((s) => s.reducedEffects);

  const open = bp.running || apkInstall.running;
  const sheetRef = useRef<HTMLDivElement>(null);
  useFocusTrap(sheetRef, open);

  const title = apkInstall.running
    ? t(lang, 'Installing APK', 'Đang cài đặt APK')
    : bp.preparingSnapshot
      ? t(lang, 'Preparing Changes', 'Đang chuẩn bị')
      : bp.action === 'remove' || bp.action === 'removeKeepData'
        ? t(lang, 'Removing Apps', 'Đang gỡ ứng dụng')
        : bp.action === 'disable'
          ? t(lang, 'Disabling Apps', 'Đang tắt ứng dụng')
          : bp.action === 'enable'
            ? t(lang, 'Enabling Apps', 'Đang bật lại ứng dụng')
            : bp.action === 'restore'
              ? t(lang, 'Restoring Apps', 'Đang khôi phục ứng dụng')
              : bp.action === 'resetUpdates'
                ? t(lang, 'Resetting App Updates', 'Đang gỡ bản cập nhật')
                : t(lang, 'Applying Changes', 'Đang áp dụng thay đổi');

  const total = Math.max(1, bp.totalSteps);
  const done = Math.min(total, bp.completedSteps);
  const activeStep = Math.min(total, Math.max(1, bp.stepIndex));
  const pct = Math.round((done / total) * 100);

  return (
    <AnimatePresence>
      {open && (
        <div
          key="progress-modal-dialog"
          role="dialog"
          aria-modal="true"
          aria-labelledby="progress-modal-title"
          className="fixed inset-0 z-50 flex items-center justify-center p-4"
        >
          <motion.div
            initial={reduced ? false : { opacity: 0 }}
            animate={{ opacity: 1 }}
            exit={reduced ? undefined : { opacity: 0 }}
            transition={reduced ? INSTANT_TRANSITION : TRANSITION_FAST_FADE}
            className="apple-scrim fixed inset-0"
          />

          <motion.div
            ref={sheetRef}
            tabIndex={-1}
            initial={reduced ? false : { opacity: 0, scale: 0.96, y: 10 }}
            animate={{ opacity: 1, scale: 1, y: 0 }}
            exit={reduced ? undefined : { opacity: 0, scale: 0.96, y: 8 }}
            transition={reduced ? INSTANT_TRANSITION : SPRING_SHEET}
            className="apple-glass-sheet relative z-10 w-full max-w-[440px] rounded-[var(--radius-sheet)] border p-5 focus:outline-none"
          >
            <h2
              id="progress-modal-title"
              className="type-title-2 text-center text-[var(--text-primary)]"
            >
              {title}
            </h2>

            {apkInstall.running ? (
              <div className="mt-4">
                <div className="flex items-center gap-3">
                  <Loader2 size={20} className="animate-spin text-[var(--accent)] shrink-0" />
                  <div className="min-w-0">
                    <div className="text-[15px] font-semibold text-[var(--text-primary)] truncate">
                      {apkInstall.label ?? 'package.apk'}
                    </div>
                    <div className="type-footnote text-[var(--text-muted)]">
                      {t(
                        lang,
                        'Sending and verifying installer...',
                        'Đang gửi và kiểm tra tệp cài đặt...',
                      )}
                      {apkInstall.splitCount > 1
                        ? ` (${apkInstall.splitCount} ${t(lang, 'files', 'tệp')})`
                        : ''}
                    </div>
                  </div>
                </div>
                <div className="mt-3.5 h-[7px] w-full rounded-full bg-[var(--bg-control)] overflow-hidden">
                  <div className="h-full w-1/2 rounded-full bg-[var(--accent)] animate-pulse" />
                </div>
                <div className="mt-4 flex justify-end">
                  <AppleButton
                    variant="secondary"
                    disabled={apkInstallCancelRequested}
                    icon={<X size={14} className="text-[var(--text-muted)]" />}
                    onClick={() => {
                      setApkInstallCancelRequested(true);
                      void desktopApi.cancelActiveBatch();
                    }}
                  >
                    {apkInstallCancelRequested
                      ? t(lang, 'Stopping...', 'Đang dừng...')
                      : t(lang, 'Stop', 'Dừng lại')}
                  </AppleButton>
                </div>
              </div>
            ) : bp.preparingSnapshot ? (
              <div className="mt-4">
                <div className="flex items-center gap-2.5 type-subheadline font-semibold text-[var(--text-primary)]">
                  <Loader2 size={18} className="animate-spin text-[var(--accent)] shrink-0" />
                  <span>
                    {t(
                      lang,
                      'Saving app state before applying changes...',
                      'Đang lưu trạng thái ứng dụng trước khi thực hiện...',
                    )}
                  </span>
                </div>
                <div className="mt-3.5 h-[7px] w-full rounded-full bg-[var(--bg-control)] overflow-hidden">
                  <div className="h-full w-1/5 rounded-full bg-[var(--accent)] animate-pulse" />
                </div>
              </div>
            ) : (
              <div className="mt-4">
                <div className="flex items-center justify-between text-[15px] font-semibold tabular-nums">
                  <span className="text-[var(--text-primary)]">
                    {progressVerb(bp.action, lang)} {activeStep} / {total}
                  </span>
                  <span className="text-[var(--accent)]">{pct}%</span>
                </div>

                {/* GPU-composited scaleX spring progress bar (zero layout thrash) */}
                <div className="mt-2 h-[8px] w-full rounded-full bg-[var(--bg-control)] overflow-hidden">
                  <motion.div
                    initial={false}
                    animate={{ scaleX: Math.max(0.02, pct / 100) }}
                    transition={reduced ? INSTANT_TRANSITION : SPRING_GENTLE}
                    style={{ transformOrigin: 'left center' }}
                    className="h-full w-full rounded-full bg-[var(--accent)]"
                  />
                </div>

                {bp.packageId && (
                  <div className="mt-3.5 flex items-center gap-2.5 rounded-[var(--radius-panel)] bg-[var(--bg-surface)] border border-[var(--border)] px-3 py-2.5">
                    <AppIcon
                      packageId={bp.packageId}
                      friendlyName={bp.friendlyName ?? bp.packageId}
                      cacheKey={
                        iconStates[bp.packageId]?.status === 'ready'
                          ? iconStates[bp.packageId]?.cacheKey
                          : undefined
                      }
                      size={28}
                    />
                    <div className="min-w-0">
                      <div className="text-[14.5px] font-semibold text-[var(--text-primary)] truncate">
                        {bp.friendlyName ?? bp.packageId}
                      </div>
                      <div className="font-mono-code text-[12px] text-[var(--text-muted)] truncate">
                        {bp.packageId}
                      </div>
                    </div>
                  </div>
                )}

                <div className="mt-4 flex items-center justify-between gap-2">
                  <div className="flex items-center gap-2 tabular-nums">
                    <PillBadge
                      label={`${bp.succeeded} ${t(lang, 'done', 'thành công')}`}
                      tone="success"
                    />
                    {bp.failed > 0 && (
                      <PillBadge
                        label={`${bp.failed} ${t(lang, 'failed', 'lỗi')}`}
                        tone="danger"
                      />
                    )}
                  </div>

                  <AppleButton
                    variant="secondary"
                    disabled={bp.cancelRequested}
                    icon={<X size={14} className="text-[var(--text-muted)]" />}
                    onClick={() => {
                      setCancelRequested(true);
                      void desktopApi.cancelActiveBatch();
                    }}
                  >
                    {bp.cancelRequested
                      ? t(lang, 'Stopping...', 'Đang dừng...')
                      : t(lang, 'Stop', 'Dừng lại')}
                  </AppleButton>
                </div>
              </div>
            )}
          </motion.div>
        </div>
      )}
    </AnimatePresence>
  );
}
