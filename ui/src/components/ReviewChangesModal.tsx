import { useEffect, useRef, useState } from 'react';
import { Check, Trash2, X } from 'lucide-react';
import { AnimatePresence, motion } from 'motion/react';
import { desktopApi } from '../api/tauri';
import { actionLabel, t } from '../lib/i18n';
import { INSTANT_TRANSITION, SPRING_SHEET, TRANSITION_FAST_FADE } from '../lib/motion';
import { useFocusTrap } from '../lib/useFocusTrap';
import { useAppStore } from '../store/useAppStore';
import type { ActionItemInput } from '../types/ipc';
import { AppIcon } from './AppIcon';
import { AppleButton, AppleCheckbox, AppleDisclosure, PillBadge } from './AppleControls';

function reversibilityPill(rev: string, lang: 'en' | 'vi') {
  switch (rev) {
    case 'reversibleViaEnable':
      return { label: t(lang, 'Easily reversible', 'Dễ bật lại'), tone: 'success' as const };
    case 'reversibleViaInstallExisting':
      return { label: t(lang, 'Restorable system app', 'Có thể khôi phục'), tone: 'warning' as const };
    case 'irreversibleUserDataLoss':
      return { label: t(lang, 'Deletes app data', 'Xóa dữ liệu app'), tone: 'danger' as const };
    default:
      return {
        label: t(lang, 'Re-update from Play Store', 'Cập nhật lại từ cửa hàng'),
        tone: 'warning' as const,
      };
  }
}

export function ReviewChangesModal({
  onRequestDryRun,
}: {
  onRequestDryRun: (items: ActionItemInput[]) => void;
}) {
  const lang = useAppStore((s) => s.lang);
  const report = useAppStore((s) => s.dryRunReport);
  const pendingDryRunItems = useAppStore((s) => s.pendingDryRunItems);
  const dryRunLoading = useAppStore((s) => s.dryRunLoading);
  const safetyMode = useAppStore((s) => s.safetyMode);
  const setSafetyMode = useAppStore((s) => s.setSafetyMode);
  const setDryRunReport = useAppStore((s) => s.setDryRunReport);
  const iconStates = useAppStore((s) => s.iconStates);
  const reduced = useAppStore((s) => s.reducedEffects);
  const pushToast = useAppStore((s) => s.pushToast);

  const [captureSnapshotFirst, setCaptureSnapshotFirst] = useState(true);
  const [expertAck, setExpertAck] = useState(false);
  const [sysUninstallAck, setSysUninstallAck] = useState(false);
  const [userDataLossAck, setUserDataLossAck] = useState(false);
  const [adbOpen, setAdbOpen] = useState(false);
  const [submitting, setSubmitting] = useState(false);

  const hasUninstallSteps = Boolean(
    report?.executableSteps.some(
      (s) => s.effectiveAction === 'remove' || s.effectiveAction === 'removeKeepData',
    ),
  );
  const keepDataActive = Boolean(
    report?.executableSteps.some((s) => s.effectiveAction === 'removeKeepData'),
  );
  const safeModeDowngraded = Boolean(
    safetyMode === 'safe' &&
      pendingDryRunItems?.some(
        (it) =>
          it.action === 'remove' ||
          it.action === 'removeKeepData' ||
          it.action === 'uninstallKeepData',
      ) &&
      report?.executableSteps.some((s) => s.effectiveAction === 'disable'),
  );

  const handleSwitchToExpertAndReplan = () => {
    if (!pendingDryRunItems || submitting || dryRunLoading) return;
    setSafetyMode('expert');
    onRequestDryRun(pendingDryRunItems);
  };

  const handleToggleKeepData = (nextKeepData: boolean) => {
    if (!pendingDryRunItems || submitting || dryRunLoading) return;
    const nextAction = nextKeepData ? 'removeKeepData' : 'remove';
    const rebuilt = pendingDryRunItems.map((it) =>
      it.action === 'remove' || it.action === 'removeKeepData' || it.action === 'uninstallKeepData'
        ? { ...it, action: nextAction }
        : it,
    );
    onRequestDryRun(rebuilt);
  };

  const sheetRef = useRef<HTMLDivElement>(null);
  useFocusTrap(sheetRef, Boolean(report));

  useEffect(() => {
    if (!report) return;
    setCaptureSnapshotFirst(true);
    setExpertAck(false);
    setSysUninstallAck(false);
    setUserDataLossAck(false);
    setAdbOpen(false);
    setSubmitting(false);
  }, [report?.planId]);

  useEffect(() => {
    if (!report) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape' && !submitting) {
        e.preventDefault();
        setDryRunReport(null);
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [report, submitting, setDryRunReport]);

  const acksOk =
    Boolean(report) &&
    (!report!.requiresExpertAck || expertAck) &&
    (!report!.requiresSystemUninstallAck || sysUninstallAck) &&
    (!report!.requiresUserDataLossAck || userDataLossAck);
  const canApply = Boolean(report && report.executableSteps.length > 0 && acksOk && !submitting);

  const handleApply = async () => {
    if (!report || !canApply) return;
    setSubmitting(true);
    try {
      await desktopApi.executePlan({
        planId: report.planId,
        expertModeAcknowledged: expertAck,
        systemUninstallAcknowledged: sysUninstallAck,
        userDataLossAcknowledged: userDataLossAck,
        captureSnapshotFirst,
      });
      setDryRunReport(null);
    } catch (e) {
      setSubmitting(false);
      pushToast({ level: 'error', en: String(e), vi: String(e) });
    }
  };

  return (
    <AnimatePresence>
      {report && (
        <div
          key="review-changes-dialog"
          role="dialog"
          aria-modal="true"
          aria-labelledby="review-changes-title"
          className="fixed inset-0 z-40 flex items-center justify-center p-4"
        >
          <motion.div
            initial={reduced ? false : { opacity: 0 }}
            animate={{ opacity: 1 }}
            exit={reduced ? undefined : { opacity: 0 }}
            transition={reduced ? INSTANT_TRANSITION : TRANSITION_FAST_FADE}
            onClick={() => !submitting && setDryRunReport(null)}
            className="apple-scrim fixed inset-0"
          />

          <motion.div
            ref={sheetRef}
            tabIndex={-1}
            initial={reduced ? false : { opacity: 0, scale: 0.96, y: 10 }}
            animate={{ opacity: 1, scale: 1, y: 0 }}
            exit={reduced ? undefined : { opacity: 0, scale: 0.96, y: 8 }}
            transition={reduced ? INSTANT_TRANSITION : SPRING_SHEET}
            className="apple-glass-sheet relative z-10 w-full max-w-[620px] max-h-[85vh] flex flex-col rounded-[var(--radius-sheet)] border p-5 focus:outline-none"
          >
            <h2
              id="review-changes-title"
              className="type-title-2 text-[var(--text-primary)]"
            >
              {t(lang, 'Review Changes', 'Xem lại thay đổi')}
            </h2>

            {/* Calm Target Banner */}
            <div className="mt-3 rounded-[var(--radius-panel)] bg-[var(--bg-surface)] border border-[var(--border)] px-3.5 py-2.5">
              <div className="type-subheadline font-semibold text-[var(--text-primary)]">
                {report.deviceModel} · {t(lang, 'Profile', 'Hồ sơ')} {report.userId}
              </div>
              <p className="type-footnote text-[var(--text-muted)] mt-0.5">
                {t(
                  lang,
                  'Nothing has changed on your phone yet. Review the list below before applying.',
                  'Chưa có thay đổi nào trên điện thoại. Hãy kiểm tra danh sách bên dưới trước khi thực hiện.',
                )}
              </p>
            </div>

            {/* Scrollable Steps / Blocked / Warnings */}
            <div className="mt-3 flex-1 min-h-0 overflow-y-auto pr-1 flex flex-col gap-2">
              <div className="type-subheadline font-semibold text-[var(--text-primary)]">
                {t(lang, 'Changes to Apply', 'Thay đổi sẽ thực hiện')} ({report.executableSteps.length})
              </div>

              {report.executableSteps.map((step) => {
                const rev = reversibilityPill(step.reversibility, lang);
                const iconInfo = iconStates[step.packageId];
                return (
                  <div
                    key={step.packageId}
                    className="rounded-[var(--radius-inner)] bg-[var(--bg-surface)] border border-[var(--border)] px-3 py-2"
                  >
                    <div className="flex flex-wrap items-center gap-2">
                      <AppIcon
                        packageId={step.packageId}
                        friendlyName={step.friendlyName}
                        cacheKey={iconInfo?.status === 'ready' ? iconInfo.cacheKey : undefined}
                        size={24}
                      />
                      <span className="text-[13.5px] font-semibold text-[var(--text-primary)]">
                        {step.friendlyName}
                      </span>
                      <PillBadge label={actionLabel(step.effectiveAction, lang)} tone="accent" />
                      <PillBadge label={rev.label} tone={rev.tone} />
                    </div>
                    <div className="font-mono-code text-[11px] text-[var(--text-muted)] mt-0.5">
                      {step.packageId}
                    </div>
                  </div>
                );
              })}

              {report.blockedItems.length > 0 && (
                <div className="mt-2">
                  <div className="type-subheadline font-semibold text-[var(--danger)]">
                    {t(lang, 'Protected (Skipped)', 'Được bảo vệ (Bỏ qua)')} ({report.blockedItems.length})
                  </div>
                  <ul className="mt-1 flex flex-col gap-1 type-footnote text-[var(--danger)]">
                    {report.blockedItems.map((b) => (
                      <li key={b.packageId}>
                        • {b.friendlyName} — {b.explanation}
                      </li>
                    ))}
                  </ul>
                </div>
              )}

              {report.warnings.length > 0 && (
                <div className="mt-2">
                  <div className="type-subheadline font-semibold text-[var(--warning)]">
                    {t(lang, 'Safety Notices', 'Lưu ý an toàn')} ({report.warnings.length})
                  </div>
                  <ul className="mt-1 flex flex-col gap-1 type-footnote text-[var(--warning)]">
                    {report.warnings.map((w, i) => (
                      <li key={i}>• {lang === 'vi' ? w.vi : w.en}</li>
                    ))}
                  </ul>
                </div>
              )}

              {safeModeDowngraded && (
                <div className="mt-2 rounded-[var(--radius-inner)] bg-[var(--accent-soft)] border border-[color-mix(in_srgb,var(--accent)_30%,transparent)] px-3 py-2.5 flex flex-wrap items-center justify-between gap-2">
                  <span className="type-footnote text-[var(--text-primary)] leading-snug flex-1 min-w-[200px]">
                    {t(
                      lang,
                      'Safe Mode automatically chose Disable for system app(s) so you can re-enable them easily. Need to uninstall for this user profile instead?',
                      'Chế độ An toàn tự chuyển ứng dụng hệ thống sang Tắt để dễ bật lại. Bạn muốn gỡ hẳn khỏi hồ sơ người dùng này?',
                    )}
                  </span>
                  <AppleButton
                    variant="secondary"
                    size="compact"
                    disabled={submitting || dryRunLoading}
                    onClick={handleSwitchToExpertAndReplan}
                  >
                    {t(lang, 'Switch to Expert Mode', 'Chuyển Chế độ Chuyên gia')}
                  </AppleButton>
                </div>
              )}

              {report.executableSteps.length > 0 && (
                <AppleDisclosure
                  className="mt-1"
                  title={t(lang, 'Technical ADB Commands', 'Lệnh ADB kỹ thuật')}
                  open={adbOpen}
                  onToggle={() => setAdbOpen((v) => !v)}
                >
                  <div className="rounded-[var(--radius-inner)] bg-[var(--bg-surface)] border border-[var(--border)] p-2.5 font-mono-code text-[11.5px] text-[var(--text-muted)] break-all flex flex-col gap-1">
                    {report.executableSteps.flatMap((s) =>
                      s.adbCommands.map((cmd, idx) => (
                        <div key={`${s.packageId}-${idx}`}>adb shell {cmd}</div>
                      )),
                    )}
                  </div>
                </AppleDisclosure>
              )}
            </div>

            {/* Safety Acknowledgments */}
            <div className="mt-3 pt-3 border-t border-[var(--border)] flex flex-col gap-2.5 text-[13px]">
              {hasUninstallSteps && pendingDryRunItems && (
                <AppleCheckbox
                  align="start"
                  checked={keepDataActive}
                  disabled={submitting || dryRunLoading}
                  onChange={handleToggleKeepData}
                  className="text-[var(--text-primary)]"
                  label={t(
                    lang,
                    'Keep app data & cache on device (-k) — re-validates plan before applying',
                    'Giữ lại dữ liệu & bộ nhớ đệm trên máy (-k) — tự động kiểm tra lại kế hoạch',
                  )}
                />
              )}

              <AppleCheckbox
                align="start"
                checked={captureSnapshotFirst}
                onChange={setCaptureSnapshotFirst}
                className="text-[var(--text-primary)]"
                label={t(
                  lang,
                  'Save app state before applying (records enabled/removed states only, not app data)',
                  'Lưu trạng thái ứng dụng trước khi chạy (chỉ lưu trạng thái bật/gỡ, không sao lưu dữ liệu trong app)',
                )}
              />

              {report.requiresExpertAck && (
                <AppleCheckbox
                  align="start"
                  tone="warning"
                  checked={expertAck}
                  onChange={setExpertAck}
                  className="text-[var(--warning)]"
                  label={t(
                    lang,
                    'I understand I am applying changes in Expert Mode.',
                    'Tôi hiểu mình đang áp dụng thay đổi ở Chế độ Chuyên gia.',
                  )}
                />
              )}

              {report.requiresSystemUninstallAck && (
                <AppleCheckbox
                  align="start"
                  tone="warning"
                  checked={sysUninstallAck}
                  onChange={setSysUninstallAck}
                  className="text-[var(--warning)]"
                  label={t(
                    lang,
                    'I confirm removing system app(s) for this profile instead of disabling.',
                    'Tôi xác nhận gỡ ứng dụng hệ thống cho hồ sơ này thay vì tạm tắt.',
                  )}
                />
              )}

              {report.requiresUserDataLossAck && (
                <AppleCheckbox
                  align="start"
                  tone="danger"
                  checked={userDataLossAck}
                  onChange={setUserDataLossAck}
                  className="text-[var(--danger)]"
                  label={t(
                    lang,
                    'I understand removing User App(s) permanently deletes their data and cannot be undone.',
                    'Tôi hiểu gỡ ứng dụng người dùng sẽ xóa vĩnh viễn dữ liệu và không thể khôi phục từ trạng thái đã lưu.',
                  )}
                />
              )}
            </div>

            {/* Footer Actions */}
            <div className="mt-4 flex items-center justify-between gap-2">
              <AppleButton
                variant="secondary"
                disabled={submitting}
                icon={<X size={14} className="text-[var(--text-muted)]" />}
                onClick={() => setDryRunReport(null)}
              >
                {t(lang, 'Cancel', 'Hủy')}
              </AppleButton>

              <AppleButton
                variant={report.requiresUserDataLossAck ? 'danger' : 'primary'}
                disabled={!canApply}
                icon={report.requiresUserDataLossAck ? <Trash2 size={14} /> : <Check size={14} />}
                onClick={() => void handleApply()}
              >
                {t(lang, 'Apply Changes', 'Áp dụng thay đổi')} ({report.executableSteps.length})
              </AppleButton>
            </div>
          </motion.div>
        </div>
      )}
    </AnimatePresence>
  );
}
