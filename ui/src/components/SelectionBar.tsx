import { useState } from 'react';
import { Ban, Check, CheckCircle2, Loader2, Play, RotateCcw, ShieldBan, Trash2, X } from 'lucide-react';
import { AnimatePresence, motion } from 'motion/react';
import { desktopApi } from '../api/tauri';
import { t } from '../lib/i18n';
import { INSTANT_TRANSITION, SPRING_SHEET } from '../lib/motion';
import { useAppStore } from '../store/useAppStore';
import type { ActionItemInput } from '../types/ipc';
import { AppleButton } from './AppleControls';

export function SelectionBar({
  onRequestDryRun,
  eligibleSafeIds = [],
}: {
  onRequestDryRun: (items: ActionItemInput[]) => void;
  eligibleSafeIds?: string[];
}) {
  const lang = useAppStore((s) => s.lang);
  const rows = useAppStore((s) => s.rows);
  const categoryFilter = useAppStore((s) => s.categoryFilter);
  const selectedPackages = useAppStore((s) => s.selectedPackages);
  const selectAllSafeRecommended = useAppStore((s) => s.selectAllSafeRecommended);
  const clearSelection = useAppStore((s) => s.clearSelection);
  const safetyMode = useAppStore((s) => s.safetyMode);
  const batchRunning = useAppStore((s) => s.batchProgress.running);
  const dryRunLoading = useAppStore((s) => s.dryRunLoading);
  const reduced = useAppStore((s) => s.reducedEffects);
  const pushToast = useAppStore((s) => s.pushToast);
  const [restricting, setRestricting] = useState(false);

  const selectedIds = Object.keys(selectedPackages);
  const count = selectedIds.length;
  const isSafeTab = categoryFilter === 'safeToClean';
  const showContextualSafePrompt = count === 0 && isSafeTab && eligibleSafeIds.length > 0;
  const remainingSafeCount = isSafeTab
    ? eligibleSafeIds.filter((id) => !selectedPackages[id]).length
    : 0;

  let hasEnabled = false;
  let hasDisabled = false;
  let hasRestorableSys = false;
  for (const r of rows) {
    if (!selectedPackages[r.packageId]) continue;
    if (r.state === 'enabled') hasEnabled = true;
    else if (r.state === 'disabled') hasDisabled = true;
    else if (r.origin !== 'user') hasRestorableSys = true;
  }
  const hasRemovable = hasEnabled || hasDisabled;
  const busy = batchRunning || dryRunLoading || restricting;

  const trigger = (action: string) => {
    onRequestDryRun(selectedIds.map((packageId) => ({ packageId, action })));
  };

  const handleBatchRestrict = async () => {
    if (busy || selectedIds.length === 0) return;
    setRestricting(true);
    try {
      await desktopApi.batchRestrictBackground({
        packageIds: selectedIds,
        mode: safetyMode,
      });
      clearSelection();
    } catch (e) {
      pushToast({ level: 'error', en: String(e), vi: String(e) });
    } finally {
      setRestricting(false);
    }
  };

  return (
    <AnimatePresence mode="wait">
      {count > 0 ? (
        <motion.div
          key="selection-bar"
          role="region"
          aria-label={t(lang, 'Selected apps actions', 'Thao tác cho ứng dụng đã chọn')}
          initial={reduced ? false : { opacity: 0, y: 14, scale: 0.985 }}
          animate={{ opacity: 1, y: 0, scale: 1 }}
          exit={reduced ? undefined : { opacity: 0, y: 12, scale: 0.985 }}
          transition={reduced ? INSTANT_TRANSITION : SPRING_SHEET}
          className="apple-glass shrink-0 mt-2.5 p-2 rounded-[var(--radius-bar)] border border-[color-mix(in_srgb,var(--accent)_40%,transparent)] flex flex-wrap items-center justify-between gap-2"
        >
          <div className="flex items-center gap-2 pl-1.5">
            <span className="text-[13.5px] font-semibold text-[var(--accent)] tabular-nums">
              {count} {t(lang, 'selected', 'đã chọn')}
            </span>
            <AppleButton
              variant="secondary"
              size="compact"
              icon={<X size={13} className="text-[var(--text-muted)]" />}
              onClick={clearSelection}
            >
              {t(lang, 'Clear', 'Bỏ chọn')}
            </AppleButton>
            {remainingSafeCount > 0 && (
              <AppleButton
                variant="link"
                disabled={busy}
                icon={<Check size={13} />}
                onClick={() => selectAllSafeRecommended(eligibleSafeIds)}
              >
                {t(lang, 'Select All Safe', 'Chọn tất cả mục an toàn')} ({eligibleSafeIds.length})
              </AppleButton>
            )}
          </div>

          <div className="flex flex-wrap items-center gap-2">
            {hasRestorableSys && (
              <AppleButton
                variant="secondary"
                disabled={busy}
                icon={<RotateCcw size={14} className="text-[var(--text-muted)]" />}
                onClick={() => trigger('restore')}
              >
                {t(lang, 'Restore', 'Khôi phục')}
              </AppleButton>
            )}
            {hasDisabled && (
              <AppleButton
                variant="secondary"
                disabled={busy}
                icon={<Play size={14} className="text-[var(--text-muted)]" />}
                onClick={() => trigger('enable')}
              >
                {t(lang, 'Enable', 'Bật lại')}
              </AppleButton>
            )}
            {hasEnabled && (
              <>
                <AppleButton
                  variant="secondary"
                  disabled={busy}
                  icon={
                    restricting ? (
                      <Loader2 size={14} className="animate-spin text-[var(--accent)]" />
                    ) : (
                      <ShieldBan size={14} className="text-[var(--warning)]" />
                    )
                  }
                  title={t(
                    lang,
                    'Stop selected apps from running in the background and put them into Restricted Standby (Safety Engine gated).',
                    'Chặn chạy ngầm và đưa các app đã chọn về mức chờ Hạn chế (kiểm duyệt bởi Safety Engine).',
                  )}
                  onClick={() => void handleBatchRestrict()}
                >
                  {t(lang, 'Restrict Background', 'Chặn chạy ngầm')}
                </AppleButton>
                <AppleButton
                  variant="primary"
                  disabled={busy}
                  icon={<Ban size={14} />}
                  onClick={() => trigger('disable')}
                >
                  {t(lang, 'Disable', 'Tắt')}
                </AppleButton>
              </>
            )}
            {hasRemovable && (
              <AppleButton
                variant="danger"
                disabled={busy}
                icon={<Trash2 size={14} />}
                onClick={() => trigger('remove')}
              >
                {t(lang, 'Remove', 'Gỡ bỏ')}
              </AppleButton>
            )}
          </div>
        </motion.div>
      ) : showContextualSafePrompt ? (
        <motion.div
          key="safe-clean-contextual-bar"
          role="region"
          aria-label={t(lang, 'Safe to clean suggestions', 'Gợi ý chọn mục an toàn')}
          initial={reduced ? false : { opacity: 0, y: 10, scale: 0.99 }}
          animate={{ opacity: 1, y: 0, scale: 1 }}
          exit={reduced ? undefined : { opacity: 0, y: 8, scale: 0.99 }}
          transition={reduced ? INSTANT_TRANSITION : SPRING_SHEET}
          className="apple-glass shrink-0 mt-2.5 px-3 py-2 rounded-[var(--radius-bar)] border border-[color-mix(in_srgb,var(--success)_35%,transparent)] flex flex-wrap items-center justify-between gap-2"
        >
          <div className="flex items-center gap-2 text-[13px] text-[var(--text-primary)]">
            <CheckCircle2 size={15} className="text-[var(--success)] shrink-0" />
            <span className="tabular-nums">
              <strong className="font-semibold">{eligibleSafeIds.length}</strong>{' '}
              {t(
                lang,
                'safe-to-clean apps eligible (protected system apps are never selected)',
                'ứng dụng an toàn có thể chọn nhanh (không bao giờ chọn app được bảo vệ)',
              )}
            </span>
          </div>
          <AppleButton
            variant="primary"
            size="compact"
            disabled={busy}
            icon={<Check size={13} />}
            onClick={() => selectAllSafeRecommended(eligibleSafeIds)}
          >
            {t(lang, 'Select All Safe', 'Chọn tất cả mục an toàn')}
          </AppleButton>
        </motion.div>
      ) : null}
    </AnimatePresence>
  );
}
