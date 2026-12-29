import { useState } from 'react';
import { ArrowLeftRight, Download, RotateCcw, ShieldCheck } from 'lucide-react';
import { desktopApi } from '../api/tauri';
import { actionLabel, formatFriendlyDate, historyActionLabel, t } from '../lib/i18n';
import { useAppStore } from '../store/useAppStore';
import type { ActionItemInput } from '../types/ipc';
import { AppIcon } from '../components/AppIcon';
import { AppleButton, AppleCard, PillBadge } from '../components/AppleControls';

const HISTORY_COLLAPSE_LIMIT = 3;
const REMOVED_SYSTEM_COLLAPSE_LIMIT = 40;

export function RecoveryPage({
  onRequestDryRun,
}: {
  onRequestDryRun: (items: ActionItemInput[]) => void;
}) {
  const lang = useAppStore((s) => s.lang);
  const activeDevice = useAppStore((s) => s.activeDevice);
  const rows = useAppStore((s) => s.rows);
  const iconStates = useAppStore((s) => s.iconStates);
  const snapshots = useAppStore((s) => s.snapshots);
  const historyOperations = useAppStore((s) => s.historyOperations);
  const unresolvedCount = useAppStore((s) => s.unresolvedJournalCount);
  const activeDiff = useAppStore((s) => s.activeSnapshotDiff);
  const setActiveDiff = useAppStore((s) => s.setActiveSnapshotDiff);
  const activeUndo = useAppStore((s) => s.activeUndoProposal);
  const setActiveUndo = useAppStore((s) => s.setActiveUndoProposal);
  const batchRunning = useAppStore((s) => s.batchProgress.running);
  const pushToast = useAppStore((s) => s.pushToast);

  const [expandedOps, setExpandedOps] = useState<Record<string, boolean>>({});
  const [showAllRemoved, setShowAllRemoved] = useState(false);

  const hasDev = Boolean(activeDevice);
  const removedSystem = rows.filter(
    (r) => r.state === 'uninstalledForUser' && r.origin !== 'user',
  );

  const handleExportScripts = async () => {
    try {
      const dir = await desktopApi.pickFolder();
      if (dir) await desktopApi.exportRecoveryScripts(dir);
    } catch (e) {
      pushToast({ level: 'error', en: String(e), vi: String(e) });
    }
  };

  const handleCompareSnapshot = async (snapshotId: string) => {
    try {
      const diff = await desktopApi.diffSnapshot(snapshotId);
      setActiveDiff(diff);
      pushToast({
        level: 'info',
        en: `Found ${diff.stateChanges.length} app state change(s) since this saved state.`,
        vi: `Phát hiện ${diff.stateChanges.length} ứng dụng thay đổi so với trạng thái đã lưu.`,
      });
    } catch (e) {
      pushToast({ level: 'error', en: String(e), vi: String(e) });
    }
  };

  const handleUndoOp = async (opId: string) => {
    try {
      const prop = await desktopApi.buildUndo(opId);
      setActiveUndo(prop);
    } catch (e) {
      pushToast({ level: 'error', en: String(e), vi: String(e) });
    }
  };

  return (
    <div className="flex-1 min-w-0 h-full overflow-y-auto px-5 py-5">
      <div className="max-w-[840px] mx-auto flex flex-col gap-3.5 pb-6">
        {/* Centered Header */}
        <div className="flex flex-wrap items-center justify-between gap-2">
          <h1 className="type-large-title text-[var(--text-primary)]">
            {t(lang, 'Recovery', 'Khôi phục')}
          </h1>
          <div className="flex items-center gap-2">
            {unresolvedCount > 0 && (
              <AppleButton
                variant="secondary"
                disabled={!hasDev}
                icon={<ShieldCheck size={14} className="text-[var(--warning)]" />}
                onClick={() => void desktopApi.reconcileJournal()}
              >
                {t(lang, 'Check Device', 'Kiểm tra máy')}
              </AppleButton>
            )}
            <AppleButton
              variant="secondary"
              disabled={!hasDev}
              icon={<Download size={14} className="text-[var(--text-muted)]" />}
              title={t(
                lang,
                'Export offline .bat and .sh recovery scripts for this device.',
                'Xuất script khôi phục ngoại tuyến (.bat và .sh) cho thiết bị này.',
              )}
              onClick={() => void handleExportScripts()}
            >
              {t(lang, 'Export Script...', 'Xuất Script...')}
            </AppleButton>
          </div>
        </div>

        <p className="text-[13.5px] text-[var(--text-muted)] -mt-2">
          {t(
            lang,
            'Restore removed system apps or compare saved states. Saved states do not back up personal app data.',
            'Khôi phục ứng dụng hệ thống đã gỡ hoặc so sánh các trạng thái đã lưu. Không sao lưu dữ liệu cá nhân bên trong app.',
          )}
        </p>

        {/* Active Undo Proposal */}
        {activeUndo && (
          <AppleCard>
            <div className="flex flex-wrap items-center justify-between gap-2">
              <h2 className="text-[15.5px] font-semibold text-[var(--accent)]">
                {t(lang, 'Undo Ready', 'Sẵn sàng hoàn tác')}
              </h2>
              <AppleButton
                variant="primary"
                disabled={activeUndo.reversibleItems.length === 0 || batchRunning}
                icon={<RotateCcw size={14} />}
                onClick={() => onRequestDryRun(activeUndo.reversibleItems)}
              >
                {t(lang, 'Review Undo', 'Xem lại hoàn tác')}
              </AppleButton>
            </div>
            <ul className="mt-2.5 flex flex-col gap-1 text-[13px] text-[var(--text-primary)]">
              {activeUndo.reversibleItems.map((it) => (
                <li key={it.packageId}>
                  • {it.packageId} → {actionLabel(it.action, lang)}
                </li>
              ))}
              {activeUndo.nonReversibleNotes.map((note, idx) => (
                <li key={idx} className="text-[var(--warning)]">
                  • {note}
                </li>
              ))}
            </ul>
          </AppleCard>
        )}

        {/* Active Snapshot Diff */}
        {activeDiff && (
          <AppleCard>
            <div className="flex flex-wrap items-center justify-between gap-2">
              <h2 className="text-[15.5px] font-semibold text-[var(--success)]">
                {t(lang, 'State Comparison', 'So sánh trạng thái')} ({activeDiff.stateChanges.length}{' '}
                {t(lang, 'changed', 'thay đổi')})
              </h2>
              <AppleButton
                variant="primary"
                disabled={activeDiff.restoreItems.length === 0 || batchRunning}
                icon={<RotateCcw size={14} />}
                onClick={() => onRequestDryRun(activeDiff.restoreItems)}
              >
                {t(lang, 'Review Restore', 'Xem lại khôi phục')}
              </AppleButton>
            </div>
            {activeDiff.stateChanges.length === 0 && activeDiff.unrestorableUserApps.length === 0 ? (
              <p className="mt-2 text-[13.5px] text-[var(--text-muted)]">
                {t(
                  lang,
                  'Your phone matches this saved state — no differences found.',
                  'Điện thoại hiện đang khớp hoàn toàn với trạng thái đã lưu này.',
                )}
              </p>
            ) : (
              <div className="mt-2 flex flex-col gap-1 text-[13px]">
                {activeDiff.stateChanges.map((ch) => (
                  <div key={ch.packageId} className="text-[var(--text-primary)]">
                    • {ch.friendlyName} — {ch.liveState} → {ch.snapshotState}
                  </div>
                ))}
                {activeDiff.unrestorableUserApps.length > 0 && (
                  <div className="mt-2">
                    <div className="font-semibold text-[var(--warning)] text-[12.5px]">
                      {t(
                        lang,
                        'Removed user apps cannot be restored from saved state:',
                        'Ứng dụng người dùng đã gỡ không thể khôi phục từ trạng thái đã lưu:',
                      )}
                    </div>
                    {activeDiff.unrestorableUserApps.map((u) => (
                      <div key={u.packageId} className="text-[12.5px] text-[var(--warning)]">
                        • {u.friendlyName} ({u.packageId})
                      </div>
                    ))}
                  </div>
                )}
              </div>
            )}
          </AppleCard>
        )}

        {/* Removed System Apps */}
        <AppleCard>
          <div className="flex flex-wrap items-center justify-between gap-2">
            <h2 className="text-[15.5px] font-semibold text-[var(--text-primary)]">
              {t(lang, 'Removed System Apps', 'Ứng dụng hệ thống đã gỡ')} ({removedSystem.length})
            </h2>
            {removedSystem.length > 0 && (
              <AppleButton
                variant="primary"
                icon={<RotateCcw size={14} />}
                onClick={() =>
                  onRequestDryRun(
                    removedSystem.map((r) => ({ packageId: r.packageId, action: 'restore' })),
                  )
                }
              >
                {t(lang, 'Restore All', 'Khôi phục tất cả')}
              </AppleButton>
            )}
          </div>

          {removedSystem.length === 0 ? (
            <p className="mt-2 text-[13.5px] text-[var(--text-muted)]">
              {t(
                lang,
                'No removed system apps found for this profile.',
                'Không có ứng dụng hệ thống nào đang bị gỡ trên hồ sơ này.',
              )}
            </p>
          ) : (
            <div className="mt-2 divide-y divide-[var(--border)]">
              {(showAllRemoved
                ? removedSystem
                : removedSystem.slice(0, REMOVED_SYSTEM_COLLAPSE_LIMIT)
              ).map((row) => (
                <div key={row.packageId} className="py-2.5 flex items-center justify-between gap-3">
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
                      size={28}
                    />
                    <div className="min-w-0">
                      <div className="text-[13.5px] font-semibold text-[var(--text-primary)] truncate">
                        {row.friendlyName}
                      </div>
                      <div className="text-[11.5px] text-[var(--text-muted)] truncate">
                        {row.packageId}
                      </div>
                    </div>
                  </div>
                  <AppleButton
                    variant="secondary"
                    icon={<RotateCcw size={14} className="text-[var(--text-muted)]" />}
                    onClick={() =>
                      onRequestDryRun([{ packageId: row.packageId, action: 'restore' }])
                    }
                  >
                    {t(lang, 'Restore', 'Khôi phục')}
                  </AppleButton>
                </div>
              ))}
              {removedSystem.length > REMOVED_SYSTEM_COLLAPSE_LIMIT && (
                <div className="pt-2.5 flex justify-center">
                  <AppleButton
                    variant="link"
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
        </AppleCard>

        {/* Saved States */}
        <AppleCard>
          <h2 className="text-[15.5px] font-semibold text-[var(--text-primary)]">
            {t(lang, 'Saved States', 'Trạng thái đã lưu')} ({snapshots.length})
          </h2>

          {snapshots.length === 0 ? (
            <p className="mt-2 text-[13.5px] text-[var(--text-muted)]">
              {t(
                lang,
                'No saved states yet. Click "Save State" on the Apps screen anytime.',
                'Chưa có trạng thái nào được lưu. Bấm "Lưu trạng thái" ở màn hình Ứng dụng.',
              )}
            </p>
          ) : (
            <div className="mt-2 divide-y divide-[var(--border)]">
              {snapshots.map((snap) => (
                <div
                  key={snap.snapshotId}
                  className="py-2.5 flex flex-wrap items-center justify-between gap-3"
                >
                  <div>
                    <div className="text-[14px] font-semibold text-[var(--text-primary)]">
                      {lang === 'vi' ? snap.labelVi : snap.labelEn}
                    </div>
                    <div className="text-[12.5px] text-[var(--text-muted)] tabular-nums">
                      {formatFriendlyDate(snap.createdAt, lang)} · {snap.packageCount}{' '}
                      {t(lang, 'apps', 'ứng dụng')}
                    </div>
                  </div>
                  <AppleButton
                    variant="secondary"
                    icon={<ArrowLeftRight size={14} className="text-[var(--text-muted)]" />}
                    onClick={() => void handleCompareSnapshot(snap.snapshotId)}
                  >
                    {t(lang, 'Compare', 'So sánh')}
                  </AppleButton>
                </div>
              ))}
            </div>
          )}
        </AppleCard>

        {/* Recent Activity */}
        <AppleCard>
          <h2 className="text-[15.5px] font-semibold text-[var(--text-primary)]">
            {t(lang, 'Recent Activity', 'Hoạt động gần đây')} ({historyOperations.length})
          </h2>

          {historyOperations.length === 0 ? (
            <p className="mt-2 text-[13.5px] text-[var(--text-muted)]">
              {t(lang, 'No changes recorded yet.', 'Chưa có thay đổi nào được ghi nhận.')}
            </p>
          ) : (
            <div className="mt-3 flex flex-col gap-2.5">
              {historyOperations.map((op) => {
                const isExpanded = Boolean(expandedOps[op.opId]);
                const shown = isExpanded ? op.items : op.items.slice(0, HISTORY_COLLAPSE_LIMIT);
                return (
                  <div
                    key={op.opId}
                    className="rounded-[10px] bg-[var(--bg-surface)] border border-[var(--border)] px-3.5 py-2.5"
                  >
                    <div className="flex flex-wrap items-center justify-between gap-2">
                      <div className="flex flex-wrap items-center gap-2">
                        <span className="text-[13.5px] font-semibold text-[var(--text-primary)] tabular-nums">
                          {formatFriendlyDate(op.createdAt, lang)}
                        </span>
                        <PillBadge
                          label={
                            op.completed
                              ? t(lang, 'Completed', 'Hoàn tất')
                              : t(lang, 'Needs Check', 'Cần kiểm tra')
                          }
                          tone={op.completed ? 'success' : 'warning'}
                        />
                        <PillBadge
                          label={`${op.items.length} ${t(lang, 'apps', 'ứng dụng')}`}
                          tone="neutral"
                        />
                      </div>

                      <AppleButton
                        variant="secondary"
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
                        icon={<RotateCcw size={14} className="text-[var(--text-muted)]" />}
                        onClick={() => void handleUndoOp(op.opId)}
                      >
                        {t(lang, 'Undo', 'Hoàn tác')}
                      </AppleButton>
                    </div>

                    <ul className="mt-2 flex flex-col gap-0.5 text-[12.5px] text-[var(--text-muted)]">
                      {shown.map((it, idx) => (
                        <li key={`${it.packageId}-${idx}`}>
                          • {it.friendlyName} — {historyActionLabel(it.action, lang)}
                        </li>
                      ))}
                    </ul>

                    {op.items.length > HISTORY_COLLAPSE_LIMIT && (
                      <AppleButton
                        variant="link"
                        className="mt-1.5 -ml-2"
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
                    )}
                  </div>
                );
              })}
            </div>
          )}
        </AppleCard>
      </div>
    </div>
  );
}
