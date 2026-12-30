import { useEffect, useRef, useState } from 'react';
import { Check, Cpu, X } from 'lucide-react';
import { AnimatePresence, motion } from 'motion/react';
import { desktopApi } from '../api/tauri';
import { formatTweakLabel, formatTweakPrevState, t } from '../lib/i18n';
import { INSTANT_TRANSITION, SPRING_SHEET, TRANSITION_FAST_FADE } from '../lib/motion';
import { useFocusTrap } from '../lib/useFocusTrap';
import { useAppStore } from '../store/useAppStore';
import { AdbCommandBlock, AppleButton, AppleDisclosure } from './AppleControls';

export function TweakReviewModal() {
  const lang = useAppStore((s) => s.lang);
  const plan = useAppStore((s) => s.tweakPlanPreview);
  const setPlan = useAppStore((s) => s.setTweakPlanPreview);
  const setDeviceHealth = useAppStore((s) => s.setDeviceHealth);
  const reduced = useAppStore((s) => s.reducedEffects);
  const pushToast = useAppStore((s) => s.pushToast);

  const [submitting, setSubmitting] = useState(false);
  const [cmdOpen, setCmdOpen] = useState(false);
  const sheetRef = useRef<HTMLDivElement>(null);
  useFocusTrap(sheetRef, Boolean(plan));

  useEffect(() => {
    if (!plan) return;
    setSubmitting(false);
    setCmdOpen(false);
  }, [plan?.planId]);

  useEffect(() => {
    if (!plan) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape' && !submitting) {
        e.preventDefault();
        setPlan(null);
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [plan, submitting, setPlan]);

  const handleApply = async () => {
    if (!plan || submitting) return;
    setSubmitting(true);
    try {
      await desktopApi.executeTweakPlan(plan.planId);
      setPlan(null);
      if (!plan.actionLabel.startsWith('SafeReboot')) {
        void desktopApi
          .probeDeviceHealth()
          .then((h) => setDeviceHealth(h))
          .catch(() => undefined);
      }
    } catch (e) {
      setSubmitting(false);
      pushToast({ level: 'error', en: String(e), vi: String(e) });
    }
  };

  const isReboot = Boolean(plan?.actionLabel.startsWith('SafeReboot'));
  const warning = plan ? (lang === 'vi' ? plan.warningVi : plan.warningEn) : null;
  const friendlyAction = plan ? formatTweakLabel(plan.actionLabel, lang) : '';
  const friendlyPrev = plan ? formatTweakPrevState(plan.previousState, lang) : null;

  return (
    <AnimatePresence>
      {plan && (
        <div
          key="tweak-review-dialog"
          role="dialog"
          aria-modal="true"
          aria-labelledby="tweak-review-title"
          className="fixed inset-0 z-50 flex items-center justify-center p-4"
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
            className="apple-glass-sheet relative z-10 w-full max-w-[520px] flex flex-col rounded-[var(--radius-sheet)] border p-5 focus:outline-none"
          >
            <div className="flex items-center gap-2">
              <Cpu size={18} className="text-[var(--accent)]" />
              <h2 id="tweak-review-title" className="type-title-2 text-[var(--text-primary)]">
                {t(lang, 'Confirm System Tweak', 'Xác nhận tinh chỉnh hệ thống')}
              </h2>
            </div>

            <div className="mt-3 rounded-[var(--radius-panel)] bg-[var(--bg-elevated)] border border-[var(--border)] px-3.5 py-2.5 flex flex-col gap-1">
              <div className="type-subheadline font-semibold text-[var(--text-primary)]">
                {plan.deviceModel}
              </div>
              <div className="text-[13.5px] font-semibold text-[var(--accent-text)]">
                {friendlyAction}
              </div>
              {friendlyPrev && (
                <div className="type-footnote text-[var(--text-muted)]">
                  {t(lang, 'Current setting', 'Hiện tại')}:{' '}
                  <span className="font-medium text-[var(--text-primary)]">{friendlyPrev}</span>
                </div>
              )}
            </div>

            {warning && (
              <div className="mt-3 rounded-[var(--radius-inner)] bg-[var(--warning-soft)] border border-[color-mix(in_srgb,var(--warning)_24%,transparent)] px-3 py-2.5 text-[13.5px] text-[var(--text-primary)] leading-snug">
                {warning}
              </div>
            )}

            <AppleDisclosure
              className="mt-3"
              title={t(lang, 'Technical Commands', 'Xem lệnh kỹ thuật')}
              open={cmdOpen}
              onToggle={() => setCmdOpen((v) => !v)}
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
                variant={isReboot ? 'danger' : 'primary'}
                loading={submitting}
                icon={<Check size={14} />}
                onClick={() => void handleApply()}
              >
                {submitting
                  ? t(lang, 'Applying', 'Đang áp dụng')
                  : isReboot
                    ? t(lang, 'Confirm Reboot', 'Xác nhận khởi động lại')
                    : t(lang, 'Apply Tweak', 'Áp dụng tinh chỉnh')}
              </AppleButton>
            </div>
          </motion.div>
        </div>
      )}
    </AnimatePresence>
  );
}
