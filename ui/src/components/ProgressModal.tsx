import { useEffect, useRef, useState } from 'react';
import {
  Check,
  ExternalLink,
  Loader2,
  PackageCheck,
  RefreshCw,
  RotateCcw,
  Sparkles,
  X,
} from 'lucide-react';
import { AnimatePresence, motion } from 'motion/react';
import { desktopApi } from '../api/tauri';
import { actionLabel, progressVerb, t } from '../lib/i18n';
import {
  INSTANT_TRANSITION,
  MODAL_ANIMATE,
  MODAL_EXIT,
  MODAL_INITIAL,
  SPRING_GENTLE,
  SPRING_SHEET,
  TRANSITION_FAST_FADE,
} from '../lib/motion';
import { useFocusTrap } from '../lib/useFocusTrap';
import { useAppStore } from '../store/useAppStore';
import { AppIcon } from './AppIcon';
import { AppleButton, AppleDisclosure, PillBadge } from './AppleControls';
import { ErrorCrossmark, SuccessCheckmark, WarningBadgeMotion } from './SuccessCheckmark';

export function ProgressModal({
  onRecheckAudit,
  onUndoOperation,
}: {
  onRecheckAudit?: () => void;
  onUndoOperation?: (opId: string) => void;
}) {
  const lang = useAppStore((s) => s.lang);
  const bp = useAppStore((s) => s.batchProgress);
  const apkInstall = useAppStore((s) => s.apkInstall);
  const apkInstallCancelRequested = useAppStore((s) => s.apkInstallCancelRequested);
  const setApkInstallCancelRequested = useAppStore((s) => s.setApkInstallCancelRequested);
  const actionCompletion = useAppStore((s) => s.actionCompletion);
  const dismissActionCompletion = useAppStore((s) => s.dismissActionCompletion);
  const iconStates = useAppStore((s) => s.iconStates);
  const setCancelRequested = useAppStore((s) => s.setCancelRequested);
  const reduced = useAppStore((s) => s.reducedEffects);

  const isRunning = bp.running || apkInstall.running;
  const showingCompletion = !isRunning && Boolean(actionCompletion);
  const open = isRunning || showingCompletion;
  const sheetRef = useRef<HTMLDivElement>(null);
  const [techOpen, setTechOpen] = useState(false);
  useFocusTrap(sheetRef, open);

  useEffect(() => {
    setTechOpen(false);
  }, [actionCompletion]);

  // Allow instant Escape / Enter dismissal when in the Completion View
  useEffect(() => {
    if (!showingCompletion) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.preventDefault();
        dismissActionCompletion();
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [showingCompletion, dismissActionCompletion]);

  const runningTitle = apkInstall.running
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
            onClick={() => {
              if (showingCompletion) dismissActionCompletion();
            }}
            className="apple-scrim fixed inset-0"
          />

          <motion.div
            ref={sheetRef}
            tabIndex={-1}
            initial={reduced ? false : MODAL_INITIAL}
            animate={MODAL_ANIMATE}
            exit={reduced ? undefined : MODAL_EXIT}
            transition={reduced ? INSTANT_TRANSITION : SPRING_SHEET}
            className="apple-glass-sheet relative z-10 w-full max-w-[480px] max-h-[84vh] flex flex-col rounded-[var(--radius-sheet)] border p-5 focus:outline-none"
          >
            <AnimatePresence mode="wait" initial={false}>
              {isRunning ? (
                <motion.div
                  key="progress-running"
                  initial={reduced ? false : { opacity: 0, y: 6 }}
                  animate={{ opacity: 1, y: 0 }}
                  exit={reduced ? undefined : { opacity: 0, y: -6 }}
                  transition={reduced ? INSTANT_TRANSITION : SPRING_GENTLE}
                  className="flex flex-col min-h-0"
                >
                <h2
                  id="progress-modal-title"
                  className="type-title-2 text-center text-[var(--text-primary)]"
                >
                  {runningTitle}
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
                        loading={apkInstallCancelRequested}
                        icon={<X size={14} className="text-[var(--text-muted)]" />}
                        onClick={() => {
                          setApkInstallCancelRequested(true);
                          void desktopApi.cancelActiveBatch();
                        }}
                      >
                        {apkInstallCancelRequested
                          ? t(lang, 'Stopping', 'Đang dừng')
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
                          'Saving app list so you can undo later...',
                          'Đang lưu danh sách ứng dụng để bạn có thể hoàn tác...',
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
                        loading={bp.cancelRequested}
                        icon={<X size={14} className="text-[var(--text-muted)]" />}
                        onClick={() => {
                          setCancelRequested(true);
                          void desktopApi.cancelActiveBatch();
                        }}
                      >
                        {bp.cancelRequested
                          ? t(lang, 'Stopping', 'Đang dừng')
                          : t(lang, 'Stop', 'Dừng lại')}
                      </AppleButton>
                    </div>
                  </div>
                )}
                </motion.div>
              ) : actionCompletion ? (
                /* Rewarding Completion View with Animated Checkmark + Itemized List */
                <motion.div
                  key={`progress-done-${actionCompletion.id}`}
                  initial={reduced ? false : { opacity: 0, y: 8, scale: 0.98 }}
                  animate={{ opacity: 1, y: 0, scale: 1 }}
                  exit={reduced ? undefined : { opacity: 0, y: -6 }}
                  transition={reduced ? INSTANT_TRANSITION : SPRING_GENTLE}
                  className="flex flex-col min-h-0"
                >
                <div className="flex flex-col items-center text-center pt-1">
                  {actionCompletion.outcome === 'success' ? (
                    <SuccessCheckmark size="lg" />
                  ) : actionCompletion.outcome === 'partial' ? (
                    <WarningBadgeMotion />
                  ) : actionCompletion.outcome === 'cancelled' ? (
                    <div className="w-[54px] h-[54px] rounded-full bg-[var(--bg-control)] border border-[var(--border)] flex items-center justify-center">
                      <X size={24} className="text-[var(--text-muted)]" />
                    </div>
                  ) : (
                    <ErrorCrossmark size="lg" />
                  )}

                  <h2
                    id="progress-modal-title"
                    className="mt-2.5 type-title-2 text-[var(--text-primary)]"
                  >
                    {lang === 'vi' ? actionCompletion.titleVi : actionCompletion.titleEn}
                  </h2>

                  {(actionCompletion.subtitleEn || actionCompletion.subtitleVi) && (
                    <p className="mt-1 type-footnote text-[var(--text-muted)]">
                      {lang === 'vi' ? actionCompletion.subtitleVi : actionCompletion.subtitleEn}
                    </p>
                  )}

                  {actionCompletion.reclaimedEstKb != null &&
                    actionCompletion.reclaimedEstKb >= 1024 && (
                      <div className="mt-2 inline-flex items-center gap-1.5 px-2.5 py-1 rounded-full bg-[var(--success-soft)] text-[var(--success)] text-[12.5px] font-semibold tabular-nums">
                        <Sparkles size={13} />
                        <span>
                          {t(
                            lang,
                            `Est. ~${Math.round(actionCompletion.reclaimedEstKb / 1024)} MB RAM freed`,
                            `Dự kiến giải phóng ~${Math.round(actionCompletion.reclaimedEstKb / 1024)} MB RAM`,
                          )}
                        </span>
                      </div>
                    )}
                </div>

                {/* Itemized List of Processed Apps */}
                {actionCompletion.items.length > 0 && (
                  <div className="mt-4 flex-1 min-h-0 overflow-y-auto rounded-[var(--radius-panel)] bg-[var(--bg-elevated)]/60 border border-[var(--border)] divide-y divide-[var(--hairline)] max-h-[260px]">
                    {actionCompletion.items.map((item, idx) => {
                      const isOk = item.status === 'succeeded';
                      const iconInfo = iconStates[item.packageId];
                      return (
                        <div
                          key={`${item.packageId}-${idx}`}
                          className="px-3 py-2 flex items-center justify-between gap-2.5 text-[13.5px]"
                        >
                          <div className="flex items-center gap-2.5 min-w-0 flex-1">
                            {actionCompletion.kind === 'apkInstall' ? (
                              <div className="w-[26px] h-[26px] rounded-[7px] bg-[var(--success-soft)] flex items-center justify-center shrink-0">
                                <PackageCheck size={15} className="text-[var(--success)]" />
                              </div>
                            ) : (
                              <AppIcon
                                packageId={item.packageId}
                                friendlyName={item.friendlyName}
                                cacheKey={
                                  iconInfo?.status === 'ready' ? iconInfo.cacheKey : undefined
                                }
                                size={26}
                              />
                            )}
                            <div className="min-w-0 flex-1">
                              <div className="font-semibold text-[var(--text-primary)] truncate">
                                {item.friendlyName}
                              </div>
                              {item.errorReason ? (
                                <div
                                  className={`text-[12px] leading-snug mt-0.5 ${
                                    item.failureCategory === 'oemBlocked' ||
                                    item.failureCategory === 'deepSleeping' ||
                                    item.failureCategory === 'stateChanged'
                                      ? 'text-[var(--text-secondary)]'
                                      : 'text-[var(--danger)]'
                                  }`}
                                >
                                  {item.errorReason}
                                  {(item.failureCategory === 'deepSleeping' ||
                                    (item.failureCategory === 'oemBlocked' &&
                                      item.action === 'enable')) &&
                                    item.packageId && (
                                      <div className="mt-1.5">
                                        <AppleButton
                                          variant="secondary"
                                          size="compact"
                                          icon={<ExternalLink size={11.5} />}
                                          onClick={() => void desktopApi.openAppInfo(item.packageId)}
                                        >
                                          {t(lang, 'Open App Settings', 'Mở cài đặt app')}
                                        </AppleButton>
                                      </div>
                                    )}
                                </div>
                              ) : item.packageId !== item.friendlyName || item.detail ? (
                                <div className="font-mono-code text-[11.5px] text-[var(--text-muted)] truncate">
                                  {item.packageId !== item.friendlyName ? item.packageId : ''}
                                  {item.packageId !== item.friendlyName && item.detail ? ' · ' : ''}
                                  {item.detail ?? ''}
                                </div>
                              ) : null}
                            </div>
                          </div>

                          <div className="shrink-0 flex items-center gap-1.5">
                            {isOk ? (
                              <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded-full bg-[var(--success-soft)] text-[var(--success)] text-[12px] font-semibold">
                                <Check size={11.5} strokeWidth={2.6} />
                                {item.action === 'installApk'
                                  ? t(lang, 'Installed', 'Đã cài')
                                  : item.action === 'restrict'
                                    ? t(lang, 'Restricted', 'Đã chặn')
                                    : actionLabel(item.action, lang)}
                              </span>
                            ) : (
                              <PillBadge
                                label={
                                  item.status === 'blocked'
                                    ? t(lang, 'Protected', 'Được bảo vệ')
                                    : item.failureCategory === 'deepSleeping'
                                      ? t(lang, 'Deep Sleep', 'Nghỉ sâu')
                                      : item.failureCategory === 'oemBlocked'
                                        ? t(lang, 'Blocked by phone', 'Hãng khóa')
                                        : item.failureCategory === 'stateChanged'
                                          ? t(lang, 'Changed', 'Đã thay đổi')
                                          : item.failureCategory === 'connectionLost'
                                            ? t(lang, 'Unverified', 'Chưa xác nhận')
                                            : t(lang, 'Failed', 'Không thành công')
                                }
                                tone={
                                  item.status === 'blocked' ||
                                  item.failureCategory === 'deepSleeping' ||
                                  item.failureCategory === 'oemBlocked' ||
                                  item.failureCategory === 'connectionLost'
                                    ? 'warning'
                                    : item.failureCategory === 'stateChanged'
                                      ? 'neutral'
                                      : 'danger'
                                }
                              />
                            )}
                          </div>
                        </div>
                      );
                    })}
                  </div>
                )}

                {/* Optional Collapsed Technical Details (power-user diagnostics, never shown by default) */}
                {actionCompletion.items.some((it) => Boolean(it.technicalDetail)) && (
                  <AppleDisclosure
                    className="mt-2.5"
                    title={t(lang, 'Technical Details', 'Xem chi tiết kỹ thuật')}
                    open={techOpen}
                    onToggle={() => setTechOpen((v) => !v)}
                  >
                    <div className="rounded-[var(--radius-inner)] bg-[var(--bg-surface)] border border-[var(--border)] px-3 py-2 font-mono-code text-[11.5px] text-[var(--text-muted)] space-y-1 max-h-[110px] overflow-y-auto select-text">
                      {actionCompletion.items
                        .filter((it) => Boolean(it.technicalDetail))
                        .map((it, i) => (
                          <div key={`${it.packageId}-tech-${i}`} className="break-words">
                            <span className="text-[var(--text-secondary)] font-semibold">
                              {it.packageId}:
                            </span>{' '}
                            {it.technicalDetail}
                          </div>
                        ))}
                    </div>
                  </AppleDisclosure>
                )}

                {/* Completion Footer Actions */}
                <div className="mt-4 flex flex-wrap items-center justify-end gap-2">
                  <div className="flex items-center gap-2">
                    {actionCompletion.canRecheckAudit && onRecheckAudit && (
                      <AppleButton
                        variant="secondary"
                        icon={<RefreshCw size={14} className="text-[var(--accent)]" />}
                        onClick={() => {
                          dismissActionCompletion();
                          onRecheckAudit();
                        }}
                      >
                        {t(lang, 'Scan Again', 'Quét lại')}
                      </AppleButton>
                    )}
                    {actionCompletion.canUndo && actionCompletion.opId && onUndoOperation && (
                      <AppleButton
                        variant="secondary"
                        icon={<RotateCcw size={14} className="text-[var(--text-muted)]" />}
                        onClick={() => {
                          const opId = actionCompletion.opId!;
                          dismissActionCompletion();
                          onUndoOperation(opId);
                        }}
                      >
                        {t(lang, 'Undo', 'Hoàn tác')}
                      </AppleButton>
                    )}
                  </div>

                  <AppleButton
                    variant="primary"
                    icon={<Check size={14} />}
                    onClick={dismissActionCompletion}
                  >
                    {t(lang, 'Done', 'Xong')}
                  </AppleButton>
                </div>
                </motion.div>
              ) : null}
            </AnimatePresence>
          </motion.div>
        </div>
      )}
    </AnimatePresence>
  );
}
