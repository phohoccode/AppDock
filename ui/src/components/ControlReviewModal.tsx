import { useEffect, useRef, useState } from 'react';
import { AlertTriangle, Check, ShieldAlert, X } from 'lucide-react';
import { AnimatePresence, motion } from 'motion/react';
import { desktopApi } from '../api/tauri';
import { useFocusTrap } from '../lib/useFocusTrap';
import { formatControlLabel, formatProfileLabel, t } from '../lib/i18n';
import { INSTANT_TRANSITION, SPRING_SHEET, TRANSITION_FAST_FADE } from '../lib/motion';
import { useAppStore } from '../store/useAppStore';
import { AdbCommandBlock, AppleButton, AppleCheckbox, AppleDisclosure } from './AppleControls';

export function ControlReviewModal() {
  const lang = useAppStore((s) => s.lang);
  const plan = useAppStore((s) => s.controlPlanPreview);
  const setPlan = useAppStore((s) => s.setControlPlanPreview);
  const removeRunningProcess = useAppStore((s) => s.removeRunningProcess);
  const pushToast = useAppStore((s) => s.pushToast);
  const reduced = useAppStore((s) => s.reducedEffects);

  const [dataLossAck, setDataLossAck] = useState(false);
  const [expertAck, setExpertAck] = useState(false);
  const [showCmds, setShowCmds] = useState(false);
  const [submitting, setSubmitting] = useState(false);
  const sheetRef = useRef<HTMLDivElement>(null);

  useFocusTrap(sheetRef, Boolean(plan));

  useEffect(() => {
    setDataLossAck(false);
    setExpertAck(false);
    setShowCmds(false);
    setSubmitting(false);
  }, [plan?.planId]);

  useEffect(() => {
    if (!plan) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape' && !submitting) {
        setPlan(null);
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [plan, submitting, setPlan]);

  const canApply =
    Boolean(plan) &&
    !submitting &&
    (!plan?.requiresDataLossAck || dataLossAck) &&
    (!plan?.requiresExpertAck || expertAck);

  const handleApply = async () => {
    if (!plan || !canApply) return;
    setSubmitting(true);
    try {
      await desktopApi.executeControlPlan({
        planId: plan.planId,
        dataLossAcknowledged: dataLossAck,
        expertAcknowledged: expertAck,
      });
      if (plan.requiresDataLossAck) {
        removeRunningProcess(plan.packageId);
      }
      setPlan(null);
    } catch (e) {
      pushToast({ level: 'error', en: String(e), vi: String(e) });
      setPlan(null);
    }
  };

  return (
    <AnimatePresence>
      {plan && (
        <div
          key="control-review-backdrop"
          className="fixed inset-0 z-50 flex items-center justify-center p-4"
          role="dialog"
          aria-modal="true"
          aria-labelledby="control-review-title"
        >
          <motion.div
            initial={reduced ? false : { opacity: 0 }}
            animate={{ opacity: 1 }}
            exit={reduced ? undefined : { opacity: 0 }}
            transition={reduced ? INSTANT_TRANSITION : TRANSITION_FAST_FADE}
            onClick={() => !submitting && setPlan(null)}
            className="apple-scrim fixed inset-0"
          />

          <motion.div
            ref={sheetRef}
            tabIndex={-1}
            initial={reduced ? false : { opacity: 0, scale: 0.96, y: 10 }}
            animate={{ opacity: 1, scale: 1, y: 0 }}
            exit={reduced ? undefined : { opacity: 0, scale: 0.96, y: 8 }}
            transition={reduced ? INSTANT_TRANSITION : SPRING_SHEET}
            className="apple-glass-sheet relative z-10 w-full max-w-[500px] rounded-[var(--radius-sheet)] border p-5 focus:outline-none"
          >
            <div className="flex items-start gap-2.5">
              {plan.requiresDataLossAck ? (
                <AlertTriangle size={20} className="text-[var(--danger)] shrink-0 mt-0.5" />
              ) : (
                <ShieldAlert size={20} className="text-[var(--accent)] shrink-0 mt-0.5" />
              )}
              <div className="min-w-0">
                <h2 id="control-review-title" className="type-title-2 text-[var(--text-primary)]">
                  {t(lang, 'Review Control Change', 'Xác nhận thay đổi ứng dụng')}
                </h2>
                <p className="mt-0.5 type-footnote text-[var(--text-muted)]">
                  {plan.deviceModel} · {formatProfileLabel(plan.userId, lang)}
                </p>
              </div>
            </div>

            <div className="mt-3 rounded-[var(--radius-panel)] bg-[var(--bg-elevated)] border border-[var(--border)] p-3 flex flex-col gap-1 text-[13.5px]">
              <div className="font-mono-code text-[12.5px] text-[var(--text-muted)] break-all">
                {plan.packageId}
              </div>
              <div className="font-semibold text-[var(--text-primary)]">
                {formatControlLabel(plan.actionLabel, lang)}
              </div>
              {plan.previousState && (
                <div className="type-footnote text-[var(--text-muted)]">
                  {t(lang, 'Current state', 'Hiện tại')}: {plan.previousState}
                </div>
              )}
            </div>

            {(plan.warningEn || plan.warningVi) && (
              <p
                className={`mt-3 text-[14px] leading-relaxed rounded-[var(--radius-inner)] px-3 py-2 border ${
                  plan.requiresDataLossAck
                    ? 'bg-[var(--danger-soft)] border-[color-mix(in_srgb,var(--danger)_30%,transparent)] text-[var(--danger)]'
                    : 'bg-[var(--warning-soft)] border-[color-mix(in_srgb,var(--warning)_30%,transparent)] text-[var(--text-primary)]'
                }`}
              >
                {lang === 'vi' ? plan.warningVi : plan.warningEn}
              </p>
            )}

            <AppleDisclosure
              className="mt-3"
              title={t(lang, 'Show technical command', 'Xem lệnh kỹ thuật')}
              open={showCmds}
              onToggle={() => setShowCmds((v) => !v)}
            >
              <AdbCommandBlock
                commands={plan.adbCommands}
                copyLabel={t(lang, 'Copy', 'Sao chép')}
                copiedLabel={t(lang, 'Copied', 'Đã chép')}
                onCopied={() =>
                  pushToast({
                    level: 'info',
                    en: 'Copied ADB command(s) to clipboard.',
                    vi: 'Đã sao chép lệnh ADB vào bộ nhớ tạm.',
                  })
                }
                onCopyFailed={() =>
                  pushToast({
                    level: 'error',
                    en: 'Could not copy ADB commands to clipboard.',
                    vi: 'Không thể sao chép lệnh ADB vào bộ nhớ tạm.',
                  })
                }
              />
            </AppleDisclosure>

            {(plan.requiresDataLossAck || plan.requiresExpertAck) && (
              <div className="mt-3 pt-3 border-t border-[var(--border)] flex flex-col gap-2">
                {plan.requiresDataLossAck && (
                  <AppleCheckbox
                    align="start"
                    checked={dataLossAck}
                    onChange={setDataLossAck}
                    className="text-[14px] text-[var(--danger)] font-medium"
                    label={t(
                      lang,
                      'I understand this permanently deletes app data and cannot be restored from backup.',
                      'Tôi hiểu thao tác này xóa vĩnh viễn dữ liệu bên trong app và không thể hoàn tác.',
                    )}
                  />
                )}
                {plan.requiresExpertAck && (
                  <AppleCheckbox
                    align="start"
                    checked={expertAck}
                    onChange={setExpertAck}
                    className="text-[14px] text-[var(--text-primary)]"
                    label={t(
                      lang,
                      'I confirm changing this setting for a system application.',
                      'Tôi xác nhận thay đổi thiết lập này trên ứng dụng hệ thống.',
                    )}
                  />
                )}
              </div>
            )}

            {submitting && (plan.requiresDataLossAck || plan.actionLabel === 'ClearCache') && (
              <p className="mt-3 type-footnote text-[var(--text-muted)]">
                {t(
                  lang,
                  'Clearing large apps can take 20–60 seconds while Android removes cached files. Please wait...',
                  'Đang xóa dữ liệu... Các ứng dụng dung lượng lớn có thể mất 20–60 giây, vui lòng đợi...',
                )}
              </p>
            )}

            <div className="mt-4 flex items-center justify-end gap-2">
              <AppleButton
                variant="secondary"
                disabled={submitting}
                icon={<X size={14} className="text-[var(--text-muted)]" />}
                onClick={() => setPlan(null)}
              >
                {t(lang, 'Cancel', 'Hủy')}
              </AppleButton>
              <AppleButton
                variant={plan.requiresDataLossAck ? 'danger' : 'primary'}
                disabled={!canApply}
                loading={submitting}
                icon={<Check size={14} />}
                onClick={() => void handleApply()}
              >
                {submitting
                  ? t(lang, 'Applying', 'Đang thực hiện')
                  : t(lang, 'Apply Change', 'Áp dụng')}
              </AppleButton>
            </div>
          </motion.div>
        </div>
      )}
    </AnimatePresence>
  );
}
