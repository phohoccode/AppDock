import { Ban, Play, RotateCcw, Trash2, X } from 'lucide-react';
import { AnimatePresence, motion } from 'motion/react';
import { t } from '../lib/i18n';
import { INSTANT_TRANSITION, SPRING_SHEET } from '../lib/motion';
import { useAppStore } from '../store/useAppStore';
import type { ActionItemInput } from '../types/ipc';
import { AppleButton } from './AppleControls';

export function SelectionBar({
  onRequestDryRun,
}: {
  onRequestDryRun: (items: ActionItemInput[]) => void;
}) {
  const lang = useAppStore((s) => s.lang);
  const rows = useAppStore((s) => s.rows);
  const selectedPackages = useAppStore((s) => s.selectedPackages);
  const clearSelection = useAppStore((s) => s.clearSelection);
  const batchRunning = useAppStore((s) => s.batchProgress.running);
  const dryRunLoading = useAppStore((s) => s.dryRunLoading);
  const reduced = useAppStore((s) => s.reducedEffects);

  const selectedIds = Object.keys(selectedPackages);
  const count = selectedIds.length;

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
  const busy = batchRunning || dryRunLoading;

  const trigger = (action: string) => {
    onRequestDryRun(selectedIds.map((packageId) => ({ packageId, action })));
  };

  return (
    <AnimatePresence>
      {count > 0 && (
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
              icon={<X size={14} className="text-[var(--text-muted)]" />}
              onClick={clearSelection}
            >
              {t(lang, 'Clear', 'Bỏ chọn')}
            </AppleButton>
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
              <AppleButton
                variant="primary"
                disabled={busy}
                icon={<Ban size={14} />}
                onClick={() => trigger('disable')}
              >
                {t(lang, 'Disable', 'Tắt')}
              </AppleButton>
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
      )}
    </AnimatePresence>
  );
}
