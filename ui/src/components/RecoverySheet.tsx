import { useEffect, useRef, useState } from 'react';
import { RotateCcw, SearchCheck, ShieldCheck, X } from 'lucide-react';
import { AnimatePresence, motion } from 'motion/react';
import { desktopApi } from '../api/tauri';
import { actionLabel, formatFriendlyDate, historyActionLabel, t } from '../lib/i18n';
import { INSTANT_TRANSITION, SPRING_SHEET, TRANSITION_FAST_FADE } from '../lib/motion';
import { useFocusTrap } from '../lib/useFocusTrap';
import { useAppStore } from '../store/useAppStore';
import type { ActionItemInput, BisectViewDto, SnapshotDto } from '../types/ipc';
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
  const safetyMode = useAppStore((s) => s.safetyMode);
  const setDryRunReport = useAppStore((s) => s.setDryRunReport);
  const reduced = useAppStore((s) => s.reducedEffects);
  const pushToast = useAppStore((s) => s.pushToast);

  const [subTab, setSubTab] = useState<RecoverySubTab>('removed');
  const [expandedOps, setExpandedOps] = useState<Record<string, boolean>>({});
  const [showAllRemoved, setShowAllRemoved] = useState(false);
  const [bisectSessions, setBisectSessions] = useState<BisectViewDto[]>([]);
  const [activeBisect, setActiveBisect] = useState<BisectViewDto | null>(null);
  const [preOtaSnaps, setPreOtaSnaps] = useState<SnapshotDto[]>([]);
  const [otaBusy, setOtaBusy] = useState(false);

  const sheetRef = useRef<HTMLDivElement>(null);
  useFocusTrap(sheetRef, open);

  const hasDev = Boolean(activeDevice);
  const removedSystem = rows.filter(
    (r) => r.state === 'uninstalledForUser' && r.origin !== 'user',
  );

  // Pick the most relevant initial sub-tab and load durable bisect / Pre-OTA state when opening
  useEffect(() => {
    if (!open) return;
    if (removedSystem.length > 0) setSubTab('removed');
    else if (historyOperations.length > 0) setSubTab('history');
    else setSubTab('removed');

    if (hasDev) {
      void desktopApi
        .listCulpritBisectSessions()
        .then((list) => {
          setBisectSessions(list);
          const cur = list.find((b) => b.session.status === 'active') ?? list[0] ?? null;
          setActiveBisect(cur);
        })
        .catch(() => undefined);
      void desktopApi
        .listPreOtaSnapshots()
        .then((snaps) => setPreOtaSnaps(snaps))
        .catch(() => undefined);
    }
  }, [open, hasDev]);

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

  const handleStartBisect = async (opId: string) => {
    try {
      const view = await desktopApi.startCulpritBisect(opId);
      setActiveBisect(view);
      setBisectSessions((prev) => [view, ...prev.filter((b) => b.session.sessionId !== view.session.sessionId)]);
    } catch (e) {
      pushToast({ level: 'error', en: String(e), vi: String(e) });
    }
  };

  const handleAdvanceBisect = async (verdict: 'fixed' | 'stillBroken' | 'inconclusive') => {
    if (!activeBisect) return;
    try {
      const view = await desktopApi.advanceCulpritBisect(activeBisect.session.sessionId, verdict);
      setActiveBisect(view);
    } catch (e) {
      pushToast({ level: 'error', en: String(e), vi: String(e) });
    }
  };

  const handlePreparePreOta = async (mode: 'otaCriticalOnly' | 'allDebloatedSystem') => {
    if (otaBusy) return;
    setOtaBusy(true);
    try {
      const res = await desktopApi.preparePreOtaRestore(mode, safetyMode);
      if (res.dryRun.executableSteps.length === 0) {
        pushToast({
          level: 'info',
          en: 'No disabled or removed system apps need restoring before updating.',
          vi: 'Hiện không có ứng dụng hệ thống nào cần khôi phục trước khi cập nhật.',
        });
        return;
      }
      setDryRunReport(res.dryRun);
    } catch (e) {
      pushToast({ level: 'error', en: String(e), vi: String(e) });
    } finally {
      setOtaBusy(false);
    }
  };

  const handlePreviewPostOta = async (snapshotId: string) => {
    if (otaBusy) return;
    setOtaBusy(true);
    try {
      const res = await desktopApi.previewPostOtaReapply(snapshotId, safetyMode, true);
      if (res.dryRun.executableSteps.length === 0) {
        pushToast({
          level: 'info',
          en: 'All apps are already in the expected state — nothing to re-apply.',
          vi: 'Tất cả ứng dụng đã ở đúng trạng thái, không có gì cần áp dụng lại.',
        });
        return;
      }
      if (res.otaFingerprintChanged) {
        pushToast({
          level: 'info',
          en: 'ROM update detected. Review the newly validated re-apply plan carefully.',
          vi: 'Phát hiện máy vừa cập nhật ROM mới. Vui lòng xem kỹ kế hoạch áp dụng lại đã được kiểm tra an toàn.',
        });
      }
      setDryRunReport(res.dryRun);
    } catch (e) {
      pushToast({ level: 'error', en: String(e), vi: String(e) });
    } finally {
      setOtaBusy(false);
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
              {/* Active Smart Rollback & Culprit Finder (Binary Search) */}
              {activeBisect && (
                <div className="rounded-[var(--radius-panel)] bg-[var(--bg-elevated)] border border-[var(--border)] px-3.5 py-3 flex flex-col gap-2 text-[13px]">
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <div className="flex items-center gap-2">
                      <SearchCheck size={15} className="text-[var(--accent)]" />
                      <span className="font-semibold text-[var(--text-primary)]">
                        {t(lang, 'Find Problem App', 'Tìm ứng dụng gây lỗi')}
                      </span>
                      <PillBadge
                        label={
                          activeBisect.session.status === 'active'
                            ? t(lang, 'Waiting for You', 'Chờ bạn kiểm tra')
                            : activeBisect.session.status === 'cancelled'
                              ? t(lang, 'Paused', 'Tạm dừng')
                              : t(lang, 'Completed', 'Hoàn tất')
                        }
                        tone={
                          activeBisect.session.status === 'completed'
                            ? 'success'
                            : activeBisect.session.status === 'cancelled'
                              ? 'warning'
                              : 'accent'
                        }
                      />
                    </div>
                    <div className="flex items-center gap-1.5">
                      {activeBisect.session.status === 'active' && (
                        <AppleButton
                          variant="secondary"
                          size="compact"
                          onClick={() =>
                            void desktopApi
                              .cancelCulpritBisect(activeBisect.session.sessionId)
                              .then(setActiveBisect)
                              .catch((e) =>
                                pushToast({ level: 'error', en: String(e), vi: String(e) }),
                              )
                          }
                        >
                          {t(lang, 'Pause', 'Tạm dừng')}
                        </AppleButton>
                      )}
                      {activeBisect.session.status === 'cancelled' && (
                        <AppleButton
                          variant="primary"
                          size="compact"
                          onClick={() =>
                            void desktopApi
                              .resumeCulpritBisect(activeBisect.session.sessionId)
                              .then(setActiveBisect)
                              .catch((e) =>
                                pushToast({ level: 'error', en: String(e), vi: String(e) }),
                              )
                          }
                        >
                          {t(lang, 'Resume', 'Tiếp tục')}
                        </AppleButton>
                      )}
                      <AppleIconButton
                        size="sm"
                        aria-label={t(lang, 'Close culprit panel', 'Đóng bảng tìm lỗi')}
                        onClick={() => setActiveBisect(null)}
                      >
                        <X size={13} />
                      </AppleIconButton>
                    </div>
                  </div>
                  <p className="type-footnote text-[var(--text-muted)]">
                    {lang === 'vi' ? activeBisect.session.noteVi : activeBisect.session.noteEn}
                  </p>
                  {activeBisect.session.status === 'active' && (
                    <ol className="rounded-[var(--radius-inner)] bg-[var(--bg-surface)] border border-[var(--hairline)] px-3 py-2 text-[12px] text-[var(--text-secondary)] space-y-1 list-decimal list-inside leading-relaxed">
                      <li>
                        {t(
                          lang,
                          `Click "Restore Probe (${activeBisect.probeRestoreItems.length})" below to temporarily turn half of the apps back on.`,
                          `Bấm "Khôi phục nhóm thử (${activeBisect.probeRestoreItems.length})" ở dưới để bật tạm một nửa nhóm ứng dụng.`,
                        )}
                      </li>
                      <li>
                        {t(
                          lang,
                          'Test your phone to see if the issue is gone, then click Fixed, Still Broken, or Inconclusive.',
                          'Dùng thử điện thoại xem lỗi đã hết chưa, rồi bấm "Đã hết lỗi", "Vẫn lỗi" hoặc "Chưa chắc chắn".',
                        )}
                      </li>
                    </ol>
                  )}
                  {activeBisect.session.confirmedCulprits.length > 0 && (
                    <div className="text-[12.5px] text-[var(--danger)] font-medium">
                      {t(lang, 'Confirmed culprit(s)', 'Thủ phạm đã xác định')}:{' '}
                      <span className="font-mono-code">
                        {activeBisect.session.confirmedCulprits.join(', ')}
                      </span>
                    </div>
                  )}
                  {activeBisect.session.inconclusiveSuspects.length > 0 && (
                    <div className="text-[12px] text-[var(--text-muted)]">
                      {t(lang, 'Inconclusive / flaky', 'Chưa rõ / chập chờn')}:{' '}
                      <span className="font-mono-code">
                        {activeBisect.session.inconclusiveSuspects.join(', ')}
                      </span>
                    </div>
                  )}
                  {activeBisect.session.status === 'active' && (
                    <div className="flex flex-wrap items-center gap-1.5 pt-1">
                      {activeBisect.probeRestoreItems.length > 0 && (
                        <AppleButton
                          variant="primary"
                          size="compact"
                          disabled={batchRunning}
                          onClick={() => onRequestDryRun(activeBisect.probeRestoreItems)}
                        >
                          {t(
                            lang,
                            `Restore Probe (${activeBisect.probeRestoreItems.length})`,
                            `Khôi phục nhóm thử (${activeBisect.probeRestoreItems.length})`,
                          )}
                        </AppleButton>
                      )}
                      <AppleButton
                        variant="secondary"
                        size="compact"
                        onClick={() => void handleAdvanceBisect('fixed')}
                      >
                        {t(lang, 'Fixed', 'Đã hết lỗi')}
                      </AppleButton>
                      <AppleButton
                        variant="secondary"
                        size="compact"
                        onClick={() => void handleAdvanceBisect('stillBroken')}
                      >
                        {t(lang, 'Still Broken', 'Vẫn lỗi')}
                      </AppleButton>
                      <AppleButton
                        variant="secondary"
                        size="compact"
                        onClick={() => void handleAdvanceBisect('inconclusive')}
                      >
                        {t(lang, 'Inconclusive', 'Chưa chắc chắn')}
                      </AppleButton>
                    </div>
                  )}
                  {activeBisect.session.status === 'completed' && (
                    <div className="flex flex-wrap items-center gap-1.5 pt-1">
                      {activeBisect.session.pendingGroups.length > 0 && (
                        <AppleButton
                          variant="secondary"
                          size="compact"
                          onClick={() =>
                            void desktopApi
                              .continueCulpritBisectMulti(activeBisect.session.sessionId)
                              .then(setActiveBisect)
                              .catch((e) =>
                                pushToast({ level: 'error', en: String(e), vi: String(e) }),
                              )
                          }
                        >
                          {t(lang, 'Find Additional Culprit', 'Tìm thêm thủ phạm khác')}
                        </AppleButton>
                      )}
                      {activeBisect.reapplyInnocentItems.length > 0 && (
                        <AppleButton
                          variant="primary"
                          size="compact"
                          disabled={batchRunning}
                          onClick={() => onRequestDryRun(activeBisect.reapplyInnocentItems)}
                        >
                          {t(
                            lang,
                            `Review Re-disable Innocent (${activeBisect.reapplyInnocentItems.length})`,
                            `Xem lại & tắt gói vô can (${activeBisect.reapplyInnocentItems.length})`,
                          )}
                        </AppleButton>
                      )}
                    </div>
                  )}
                </div>
              )}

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

                            <div className="flex items-center gap-1.5">
                              {op.hasReversible && op.items.length >= 2 && (
                                <AppleButton
                                  variant="secondary"
                                  size="compact"
                                  icon={<SearchCheck size={13} className="text-[var(--accent)]" />}
                                  onClick={() => void handleStartBisect(op.opId)}
                                >
                                  {t(lang, 'Find Culprit', 'Tìm gói lỗi')}
                                </AppleButton>
                              )}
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

              {/* Pre-OTA Restore & Post-OTA Re-apply */}
              {hasDev && (
                <div className="pt-3 border-t border-[var(--hairline)] flex flex-col gap-2 text-[13px]">
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <div>
                      <div className="font-semibold text-[var(--text-primary)]">
                        {t(lang, 'System Update Prep (OTA)', 'Chuẩn bị Cập nhật Hệ thống (OTA)')}
                      </div>
                      <p className="type-footnote text-[var(--text-muted)]">
                        {t(
                          lang,
                          'Save a checkpoint before updating Android, temporarily restore apps needed for the update, then safely re-check afterward.',
                          'Lưu mốc trước khi cập nhật Android, tạm khôi phục các ứng dụng cần cho bản cập nhật, và kiểm tra lại qua bộ lọc an toàn sau khi cập nhật xong.',
                        )}
                      </p>
                    </div>
                    <div className="flex flex-wrap items-center gap-1.5">
                      <AppleButton
                        variant="secondary"
                        size="compact"
                        disabled={batchRunning}
                        loading={otaBusy}
                        onClick={() => void handlePreparePreOta('otaCriticalOnly')}
                      >
                        {t(lang, 'Pre-OTA (Critical)', 'Trước cập nhật (Thiết yếu)')}
                      </AppleButton>
                      <AppleButton
                        variant="secondary"
                        size="compact"
                        disabled={batchRunning}
                        loading={otaBusy}
                        onClick={() => void handlePreparePreOta('allDebloatedSystem')}
                      >
                        {t(lang, 'Pre-OTA (Restore All)', 'Trước cập nhật (Khôi phục hết)')}
                      </AppleButton>
                    </div>
                  </div>
                  {preOtaSnaps.length > 0 && (
                    <div className="flex flex-col gap-1.5 pt-1">
                      {preOtaSnaps.slice(0, 3).map((s) => (
                        <div
                          key={s.snapshotId}
                          className="rounded-[var(--radius-inner)] bg-[var(--bg-elevated)] border border-[var(--border)] px-3 py-2 flex items-center justify-between gap-2"
                        >
                          <div className="min-w-0">
                            <div className="font-medium text-[var(--text-primary)] truncate">
                              {lang === 'vi' ? s.labelVi : s.labelEn}
                            </div>
                            <div className="text-[11.5px] text-[var(--text-muted)]">
                              {formatFriendlyDate(s.createdAt, lang)}
                            </div>
                          </div>
                          <AppleButton
                            variant="primary"
                            size="compact"
                            disabled={batchRunning}
                            loading={otaBusy}
                            onClick={() => void handlePreviewPostOta(s.snapshotId)}
                          >
                            {t(lang, 'Post-OTA Re-apply', 'Áp dụng lại sau cập nhật')}
                          </AppleButton>
                        </div>
                      ))}
                    </div>
                  )}
                </div>
              )}
              {bisectSessions.length > 1 && !activeBisect && (
                <div className="text-[12px] text-[var(--text-muted)]">
                  <button
                    type="button"
                    className="underline cursor-pointer"
                    onClick={() => setActiveBisect(bisectSessions[0])}
                  >
                    {t(lang, 'Resume previous culprit search', 'Mở lại phiên tìm lỗi gần nhất')}
                  </button>
                </div>
              )}
            </div>
          </motion.div>
        </div>
      )}
    </AnimatePresence>
  );
}
