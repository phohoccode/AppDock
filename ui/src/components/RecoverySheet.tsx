import { useEffect, useRef, useState } from 'react';
import { RotateCcw, ShieldCheck, X } from 'lucide-react';
import { AnimatePresence, motion } from 'motion/react';
import { desktopApi } from '../api/tauri';
import { actionLabel, formatFriendlyDate, historyActionLabel, t } from '../lib/i18n';
import { INSTANT_TRANSITION, SPRING_SHEET, TRANSITION_FAST_FADE } from '../lib/motion';
import { useFocusTrap } from '../lib/useFocusTrap';
import { useAppStore } from '../store/useAppStore';
import type { ActionItemInput } from '../types/ipc';
import { AppIcon } from './AppIcon';
import { AppleButton, AppleIconButton, PillBadge, SegmentedControl } from './AppleControls';

const HISTORY_COLLAPSE_LIMIT = 3;
const REMOVED_SYSTEM_COLLAPSE_LIMIT = 40;

type RecoverySubTab = 'removed' | 'history';

export function RecoverySheet({
  onRequestDryRun,
}: {
  onRequestDryRun: (items: ActionItemInput[]) => void;
}) {
  const lang = useAppStore((s) => s.lang);
  const open = useAppStore((s) => s.activeUtilitySheet === 'recovery');
  const setActiveUtilitySheet = useAppStore((s) => s.setActiveUtilitySheet);
  const activeDevice = useAppStore((s) => s.activeDevice);
  const rows = useAppStore((s) => s.rows);
  const iconStates = useAppStore((s) => s.iconStates);
  const historyOperations = useAppStore((s) => s.historyOperations);
  const unresolvedCount = useAppStore((s) => s.unresolvedJournalCount);
  const activeUndo = useAppStore((s) => s.activeUndoProposal);
  const setActiveUndo = useAppStore((s) => s.setActiveUndoProposal);
  const batchRunning = useAppStore((s) => s.batchProgress.running);
  const reduced = useAppStore((s) => s.reducedEffects);
  const pushToast = useAppStore((s) => s.pushToast);

  const [subTab, setSubTab] = useState<RecoverySubTab>('removed');
  const [expandedOps, setExpandedOps] = useState<Record<string, boolean>>({});
  const [showAllRemoved, setShowAllRemoved] = useState(false);

  const sheetRef = useRef<HTMLDivElement>(null);
  useFocusTrap(sheetRef, open);

  const hasDev = Boolean(activeDevice);
  const removedSystem = rows.filter(
    (r) => r.state === 'uninstalledForUser' && r.origin !== 'user',
  );

  // Pick the most relevant initial sub-tab when opening
  useEffect(() => {
    if (!open) return;
    if (removedSystem.length > 0) setSubTab('removed');
    else if (historyOperations.length > 0) setSubTab('history');
    else setSubTab('removed');
  }, [open]);

  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.preventDefault();
        e.stopImmediatePropagation();
        setActiveUtilitySheet(null);
      }
    };
    window.addEventListener('keydown', onKey, true);
    return () => window.removeEventListener('keydown', onKey, true);
  }, [open, setActiveUtilitySheet]);

  const handleUndoOp = async (opId: string) => {
    try {
      const prop = await desktopApi.buildUndo(opId);
      if (prop.reversibleItems.length === 0 && prop.nonReversibleNotes.length === 0) {
        pushToast({
          level: 'info',
          en: 'Nothing left to undo for this operation.',
          vi: 'Không còn mục nào có thể hoàn tác trong thao tác này.',
        });
        return;
      }
      setActiveUndo(prop);
    } catch (e) {
      pushToast({ level: 'error', en: String(e), vi: String(e) });
    }
  };

  return (
    <AnimatePresence>
      {open && (
        <div
          key="recovery-sheet-dialog"
          role="dialog"
          aria-modal="true"
          aria-labelledby="recovery-sheet-title"
          className="fixed inset-0 z-40 flex items-center justify-center p-4"
        >
          <motion.div
            initial={reduced ? false : { opacity: 0 }}
            animate={{ opacity: 1 }}
            exit={reduced ? undefined : { opacity: 0 }}
            transition={reduced ? INSTANT_TRANSITION : TRANSITION_FAST_FADE}
            onClick={() => setActiveUtilitySheet(null)}
            className="apple-scrim fixed inset-0"
          />

          <motion.div
            ref={sheetRef}
            tabIndex={-1}
            initial={reduced ? false : { opacity: 0, scale: 0.97, y: 8 }}
            animate={{ opacity: 1, scale: 1, y: 0 }}
            exit={reduced ? undefined : { opacity: 0, scale: 0.97, y: 8 }}
            transition={reduced ? INSTANT_TRANSITION : SPRING_SHEET}
            className="apple-glass-sheet relative z-10 w-full max-w-[640px] max-h-[82vh] flex flex-col rounded-[var(--radius-sheet)] border overflow-hidden focus:outline-none"
          >
            {/* Flat Header */}
            <div className="shrink-0 px-5 pt-4 pb-3 border-b border-[var(--hairline)] flex flex-col gap-3">
              <div className="flex items-start justify-between gap-3">
                <div className="min-w-0">
                  <h2 id="recovery-sheet-title" className="type-title-3 text-[var(--text-primary)]">
                    {t(lang, 'Recovery & Undo', 'Khôi phục & Hoàn tác')}
                  </h2>
                  <p className="type-footnote text-[var(--text-muted)] mt-0.5">
                    {t(
                      lang,
                      'Restore removed system apps or undo recent actions. Removed user app data cannot be restored.',
                      'Khôi phục ứng dụng hệ thống đã gỡ hoặc hoàn tác các thao tác gần đây. Dữ liệu app người dùng đã gỡ không thể khôi phục.',
                    )}
                  </p>
                </div>

                <div className="flex items-center gap-1.5 shrink-0">
                  {unresolvedCount > 0 && (
                    <AppleButton
                      variant="secondary"
                      size="compact"
                      disabled={!hasDev}
                      icon={<ShieldCheck size={13} className="text-[var(--warning)]" />}
                      onClick={() => void desktopApi.reconcileJournal()}
                    >
                      {t(lang, 'Check Device', 'Kiểm tra máy')}
                    </AppleButton>
                  )}
                  <AppleIconButton
                    size="sm"
                    aria-label={t(lang, 'Close', 'Đóng')}
                    onClick={() => setActiveUtilitySheet(null)}
                  >
                    <X size={15} />
                  </AppleIconButton>
                </div>
              </div>

              <SegmentedControl
                layoutId="recovery-sheet-tab"
                ariaLabel={t(lang, 'Recovery sections', 'Mục khôi phục')}
                fullWidth
                value={subTab}
                onChange={setSubTab}
                options={[
                  {
                    value: 'removed',
                    label: `${t(lang, 'Removed System Apps', 'App hệ thống đã gỡ')} (${removedSystem.length})`,
                  },
                  {
                    value: 'history',
                    label: `${t(lang, 'Recent Undo', 'Hoàn tác gần đây')} (${historyOperations.length})`,
                  },
                ]}
              />
            </div>

            {/* Scrollable Flat Content */}
            <div className="flex-1 min-h-0 overflow-y-auto px-5 py-4 flex flex-col gap-4">
              {/* Dismissible Active Undo Banner */}
              {activeUndo && (
                <div className="rounded-[var(--radius-panel)] bg-[var(--accent-soft)] border border-[color-mix(in_srgb,var(--accent)_28%,transparent)] px-3.5 py-3 flex flex-col gap-2">
                  <div className="flex items-center justify-between gap-2">
                    <span className="text-[13.5px] font-semibold text-[var(--accent-text)]">
                      {t(lang, 'Undo Ready', 'Sẵn sàng hoàn tác')}
                    </span>
                    <div className="flex items-center gap-1.5">
                      {activeUndo.reversibleItems.length > 0 && (
                        <AppleButton
                          variant="primary"
                          size="compact"
                          disabled={batchRunning}
                          icon={<RotateCcw size={13} />}
                          onClick={() => onRequestDryRun(activeUndo.reversibleItems)}
                        >
                          {t(lang, 'Review Undo', 'Xem lại hoàn tác')}
                        </AppleButton>
                      )}
                      <AppleIconButton
                        size="sm"
                        aria-label={t(lang, 'Dismiss undo summary', 'Đóng tóm tắt hoàn tác')}
                        onClick={() => setActiveUndo(null)}
                      >
                        <X size={13} />
                      </AppleIconButton>
                    </div>
                  </div>
                  {(activeUndo.reversibleItems.length > 0 ||
                    activeUndo.nonReversibleNotes.length > 0) && (
                    <ul className="flex flex-col gap-0.5 text-[13.5px] text-[var(--text-primary)]">
                      {activeUndo.reversibleItems.map((it) => (
                        <li key={it.packageId}>
                          • {it.packageId} → {actionLabel(it.action, lang)}
                        </li>
                      ))}
                      {activeUndo.nonReversibleNotes.map((note, idx) => (
                        <li key={idx} className="text-[var(--text-secondary)]">
                          • {note}
                        </li>
                      ))}
                    </ul>
                  )}
                </div>
              )}

              {/* Sub-tab 1: Removed System Apps */}
              {subTab === 'removed' && (
                <div className="flex flex-col gap-2">
                  {removedSystem.length > 0 && (
                    <div className="flex items-center justify-between gap-2 pb-1">
                      <span className="type-footnote text-[var(--text-muted)]">
                        {t(
                          lang,
                          'System apps removed for this profile can be restored anytime.',
                          'Ứng dụng hệ thống đã gỡ cho hồ sơ này có thể khôi phục bất cứ lúc nào.',
                        )}
                      </span>
                      <AppleButton
                        variant="primary"
                        size="compact"
                        disabled={batchRunning}
                        icon={<RotateCcw size={13} />}
                        onClick={() =>
                          onRequestDryRun(
                            removedSystem.map((r) => ({
                              packageId: r.packageId,
                              action: 'restore',
                            })),
                          )
                        }
                      >
                        {t(lang, 'Restore All', 'Khôi phục tất cả')}
                      </AppleButton>
                    </div>
                  )}

                  {removedSystem.length === 0 ? (
                    <p className="py-6 text-center type-body text-[var(--text-muted)]">
                      {t(
                        lang,
                        'No removed system apps found for this profile.',
                        'Không có ứng dụng hệ thống nào đang bị gỡ trên hồ sơ này.',
                      )}
                    </p>
                  ) : (
                    <div className="divide-y divide-[var(--hairline)] border-t border-b border-[var(--hairline)]">
                      {(showAllRemoved
                        ? removedSystem
                        : removedSystem.slice(0, REMOVED_SYSTEM_COLLAPSE_LIMIT)
                      ).map((row) => (
                        <div
                          key={row.packageId}
                          className="py-2.5 flex items-center justify-between gap-3"
                        >
                          <div className="flex items-center gap-2.5 min-w-0">
                            <AppIcon
                              packageId={row.packageId}
                              friendlyName={row.friendlyName}
                              origin={row.origin}
                              cacheKey={
                                iconStates[row.packageId]?.status === 'ready'
                                  ? iconStates[row.packageId]?.cacheKey
                                  : undefined
                              }
                              size={26}
                            />
                            <div className="min-w-0">
                              <div className="text-[14px] font-semibold text-[var(--text-primary)] truncate">
                                {row.friendlyName}
                              </div>
                              <div className="font-mono-code text-[12px] text-[var(--text-muted)] truncate">
                                {row.packageId}
                              </div>
                            </div>
                          </div>
                          <AppleButton
                            variant="secondary"
                            size="compact"
                            icon={<RotateCcw size={13} className="text-[var(--text-muted)]" />}
                            onClick={() =>
                              onRequestDryRun([{ packageId: row.packageId, action: 'restore' }])
                            }
                          >
                            {t(lang, 'Restore', 'Khôi phục')}
                          </AppleButton>
                        </div>
                      ))}
                      {removedSystem.length > REMOVED_SYSTEM_COLLAPSE_LIMIT && (
                        <div className="py-2 flex justify-center">
                          <AppleButton
                            variant="link"
                            size="compact"
                            onClick={() => setShowAllRemoved((v) => !v)}
                          >
                            {showAllRemoved
                              ? t(lang, 'Show fewer apps', 'Thu gọn danh sách')
                              : `${t(lang, 'Show all removed system apps', 'Xem tất cả ứng dụng hệ thống đã gỡ')} (+${
                                  removedSystem.length - REMOVED_SYSTEM_COLLAPSE_LIMIT
                                })`}
                          </AppleButton>
                        </div>
                      )}
                    </div>
                  )}
                </div>
              )}

              {/* Sub-tab 2: Recent Undo */}
              {subTab === 'history' &&
                (historyOperations.length === 0 ? (
                  <p className="py-6 text-center type-body text-[var(--text-muted)]">
                    {t(lang, 'No changes recorded yet.', 'Chưa có thay đổi nào được ghi nhận.')}
                  </p>
                ) : (
                  <div className="divide-y divide-[var(--border)] border-t border-b border-[var(--border)]">
                    {historyOperations.map((op) => {
                      const isExpanded = Boolean(expandedOps[op.opId]);
                      const shown = isExpanded ? op.items : op.items.slice(0, HISTORY_COLLAPSE_LIMIT);
                      return (
                        <div key={op.opId} className="py-3 flex flex-col gap-1.5">
                          <div className="flex flex-wrap items-center justify-between gap-2">
                            <div className="flex flex-wrap items-center gap-2">
                              <span className="text-[14px] font-semibold text-[var(--text-primary)] tabular-nums">
                                {formatFriendlyDate(op.createdAt, lang)}
                              </span>
                              <PillBadge
                                label={
                                  op.completed
                                    ? t(lang, 'Completed', 'Hoàn tất')
                                    : t(lang, 'Incomplete', 'Chưa hoàn tất')
                                }
                                tone={op.completed ? 'success' : 'warning'}
                              />
                              <span className="type-footnote text-[var(--text-muted)] tabular-nums">
                                {op.items.length} {t(lang, 'apps', 'ứng dụng')}
                              </span>
                            </div>

                            <AppleButton
                              variant="secondary"
                              size="compact"
                              disabled={!op.hasReversible}
                              title={
                                op.hasReversible
                                  ? undefined
                                  : t(
                                      lang,
                                      'Removed user apps cannot be restored automatically.',
                                      'Ứng dụng người dùng đã gỡ không thể tự động hoàn tác.',
                                    )
                              }
                              icon={<RotateCcw size={13} className="text-[var(--text-muted)]" />}
                              onClick={() => void handleUndoOp(op.opId)}
                            >
                              {t(lang, 'Undo', 'Hoàn tác')}
                            </AppleButton>
                          </div>

                          <ul className="flex flex-col gap-1 text-[13.5px] text-[var(--text-muted)]">
                            {shown.map((it, idx) => {
                              const errText = lang === 'vi' ? it.errorVi : it.errorEn;
                              return (
                                <li key={`${it.packageId}-${idx}`} className="leading-snug">
                                  <span>
                                    • {it.friendlyName} - {historyActionLabel(it.action, lang)}
                                  </span>
                                  {it.failed && (
                                    <span className="ml-1.5 text-[var(--danger)] font-medium">
                                      ({t(lang, 'Failed', 'Lỗi')})
                                    </span>
                                  )}
                                  {it.failed && errText && (
                                    <div className="pl-3 mt-0.5 text-[12.5px] text-[var(--text-secondary)]">
                                      {errText}
                                    </div>
                                  )}
                                </li>
                              );
                            })}
                          </ul>

                          {op.items.length > HISTORY_COLLAPSE_LIMIT && (
                            <div>
                              <AppleButton
                                variant="link"
                                size="compact"
                                className="-ml-2"
                                onClick={() =>
                                  setExpandedOps((prev) => ({ ...prev, [op.opId]: !isExpanded }))
                                }
                              >
                                {isExpanded
                                  ? t(lang, 'Show less', 'Thu gọn')
                                  : `${t(lang, 'Show all', 'Xem tất cả')} (+${
                                      op.items.length - HISTORY_COLLAPSE_LIMIT
                                    } ${t(lang, 'more', 'mục nữa')})`}
                              </AppleButton>
                            </div>
                          )}
                        </div>
                      );
                    })}
                  </div>
                ))}
            </div>
          </motion.div>
        </div>
      )}
    </AnimatePresence>
  );
}
