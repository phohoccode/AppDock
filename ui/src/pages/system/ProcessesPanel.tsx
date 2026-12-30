import { useMemo, useState } from 'react';
import { Activity, Loader2, ShieldBan, Square } from 'lucide-react';
import { desktopApi } from '../../api/tauri';
import { formatProcessCategory, t } from '../../lib/i18n';
import { useAppStore } from '../../store/useAppStore';
import type { PackageRowDto } from '../../types/ipc';
import { AppleButton, AppleCard, PillBadge } from '../../components/AppleControls';

export function ProcessesPanel({
  rowByPkg,
  rowMap,
  restrictingPkg,
  onRestrictSingle,
  onJumpToInspect,
}: {
  rowByPkg: Map<string, PackageRowDto>;
  rowMap: Map<string, string>;
  restrictingPkg: string | null;
  onRestrictSingle: (packageId: string) => Promise<void>;
  onJumpToInspect: (packageId: string) => void;
}) {
  const lang = useAppStore((s) => s.lang);
  const activeDevice = useAppStore((s) => s.activeDevice);
  const detailsCache = useAppStore((s) => s.detailsCache);
  const runningProcesses = useAppStore((s) => s.runningProcesses);
  const setRunningProcesses = useAppStore((s) => s.setRunningProcesses);
  const restrictedPkgs = useAppStore((s) => s.restrictedPackages);
  const restrictFailedPkgs = useAppStore((s) => s.restrictFailedPackages);
  const pushToast = useAppStore((s) => s.pushToast);

  const [loadingProcs, setLoadingProcs] = useState(false);

  const maxProcPss = useMemo(
    () => runningProcesses.slice(0, 25).reduce((m, p) => Math.max(m, p.pssKb), 1),
    [runningProcesses],
  );

  const handleLoadProcesses = async () => {
    if (!activeDevice) return;
    setLoadingProcs(true);
    try {
      const list = await desktopApi.loadRunningProcesses();
      setRunningProcesses(list);
      if (list.length === 0) {
        pushToast({
          level: 'info',
          en: 'No running app processes reported by the device.',
          vi: 'Thiết bị không trả về tiến trình ứng dụng nào đang chạy.',
        });
      }
    } catch (e) {
      pushToast({ level: 'error', en: String(e), vi: String(e) });
    } finally {
      setLoadingProcs(false);
    }
  };

  const handleRestrictSingle = onRestrictSingle;
  const jumpToInspect = onJumpToInspect;

  return (
        <div aria-label={t(lang, 'Apps Using the Most RAM', 'Ứng dụng đang dùng nhiều RAM nhất')}>
          <h2 className="type-section-label px-1 mb-1.5">
            {t(lang, 'Apps Using the Most RAM', 'Ứng dụng đang dùng nhiều RAM nhất')}
            {runningProcesses.length > 0 ? ` (${Math.min(25, runningProcesses.length)})` : ''}
          </h2>
          <AppleCard padded={false} className="divide-y divide-[var(--border)]">
            <div className="px-4 py-3 flex flex-wrap items-center justify-between gap-2">
              <p className="type-footnote text-[var(--text-muted)] flex-1 min-w-[240px]">
                {t(
                  lang,
                  'See which apps are using the most memory right now. You can stop them or limit background activity safely.',
                  'Xem các ứng dụng đang chiếm nhiều bộ nhớ RAM nhất hiện tại. Bạn có thể buộc dừng hoặc chặn chạy nền an toàn.',
                )}
              </p>
              <AppleButton
                variant="secondary"
                disabled={loadingProcs}
                icon={
                  loadingProcs ? (
                    <Loader2 size={15} className="animate-spin text-[var(--accent)]" />
                  ) : (
                    <Activity size={15} className="text-[var(--text-muted)]" />
                  )
                }
                onClick={() => void handleLoadProcesses()}
              >
                {runningProcesses.length > 0
                  ? t(lang, 'Refresh RAM', 'Quét lại RAM')
                  : t(lang, 'Scan RAM', 'Quét RAM')}
              </AppleButton>
            </div>

            {runningProcesses.length > 0 && (
              <div className="divide-y divide-[var(--border)]">
                {runningProcesses.slice(0, 25).map((proc, idx) => {
                  const matchedRow = rowByPkg.get(proc.packageId);
                  const cachedDet = detailsCache[proc.packageId];
                  const cachedBgOp = cachedDet?.appOps?.find(
                    (o) => o.op === 'RUN_ANY_IN_BACKGROUND',
                  );
                  const restrictedFromDetails = Boolean(
                    (cachedBgOp &&
                      (cachedBgOp.effectiveMode === 'ignore' ||
                        cachedBgOp.effectiveMode === 'deny')) ||
                      cachedDet?.standbyBucket === 'restricted',
                  );
                  const isProtected = Boolean(matchedRow?.safetyLocked);
                  const isRestricting = restrictingPkg === proc.packageId;
                  const isRestricted =
                    Boolean(restrictedPkgs[proc.packageId]) || restrictedFromDetails;
                  const failReason = restrictFailedPkgs[proc.packageId];
                  const isExemptedFail = Boolean(failReason?.includes('STANDBY_EXEMPTED'));
                  const lockTip = isProtected
                    ? (matchedRow?.lockReason ??
                      t(
                        lang,
                        'Protected core component cannot be restricted',
                        'Thành phần hệ thống cốt lõi được bảo vệ, không thể chặn',
                      ))
                    : undefined;
                  return (
                    <div
                      key={`${proc.packageId}-${proc.pid ?? idx}`}
                      className="px-4 py-2 flex flex-wrap items-center justify-between gap-2 text-[13.5px]"
                    >
                      <div className="min-w-0 flex-1">
                        <div className="flex flex-wrap items-center gap-2">
                          <span className="font-semibold text-[var(--text-primary)] truncate">
                            {rowMap.get(proc.packageId) ?? proc.packageId}
                          </span>
                          <PillBadge
                            label={formatProcessCategory(proc.category, lang)}
                            tone="neutral"
                          />
                          {isProtected && (
                            <PillBadge label={t(lang, 'Protected', 'Được bảo vệ')} tone="danger" />
                          )}
                          {isRestricted && (
                            <PillBadge label={t(lang, 'Restricted', 'Đã chặn nền')} tone="success" />
                          )}
                          {!isRestricted && failReason && (
                            <PillBadge
                              label={
                                isExemptedFail
                                  ? t(lang, 'System Priority', 'Máy ưu tiên')
                                  : t(lang, 'Not Restricted', 'Chưa chặn được')
                              }
                              tone="warning"
                              title={failReason}
                            />
                          )}
                        </div>
                        <div className="font-mono-code text-[12px] text-[var(--text-muted)] truncate">
                          {proc.packageId}
                        </div>
                      </div>
                      <div className="flex items-center gap-2 shrink-0">
                        <div className="hidden sm:flex items-center gap-2">
                          <div className="w-[56px] h-[3px] rounded-full bg-[var(--bg-control)] overflow-hidden">
                            <div
                              className="h-full rounded-full bg-[var(--accent-bright)]"
                              style={{
                                width: `${Math.max(6, Math.min(100, Math.round((proc.pssKb / maxProcPss) * 100)))}%`,
                              }}
                            />
                          </div>
                          <span className="font-mono-code text-[12px] font-medium text-[var(--text-primary)] tabular-nums min-w-[60px] text-right">
                            {(proc.pssKb / 1024).toFixed(1)} MB
                          </span>
                        </div>
                        <span className="sm:hidden font-mono-code text-[12px] font-medium text-[var(--text-primary)] tabular-nums">
                          {(proc.pssKb / 1024).toFixed(1)} MB
                        </span>
                        <AppleButton
                          variant="ghost"
                          size="compact"
                          onClick={() => jumpToInspect(proc.packageId)}
                        >
                          {t(lang, 'Inspect', 'Xem')}
                        </AppleButton>
                        <AppleButton
                          variant="secondary"
                          size="compact"
                          disabled={isProtected}
                          icon={<Square size={10.5} className="text-[var(--text-muted)]" />}
                          title={lockTip ?? t(lang, 'Force stop app', 'Buộc dừng')}
                          onClick={() => void desktopApi.forceStopPackage(proc.packageId)}
                        >
                          {t(lang, 'Stop', 'Dừng')}
                        </AppleButton>
                        <AppleButton
                          variant={isRestricted ? 'toggle' : 'secondary'}
                          active={isRestricted}
                          size="compact"
                          disabled={isProtected || Boolean(restrictingPkg)}
                          icon={
                            isRestricting ? (
                              <Loader2 size={12} className="animate-spin text-[var(--accent)]" />
                            ) : (
                              <ShieldBan
                                size={12}
                                className={
                                  isRestricted ? 'text-[var(--accent)]' : 'text-[var(--warning)]'
                                }
                              />
                            )
                          }
                          title={
                            lockTip ??
                            failReason ??
                            t(
                              lang,
                              'Limit this app from running in the background to save RAM and battery',
                              'Chặn ứng dụng này tự chạy nền để tiết kiệm RAM và pin',
                            )
                          }
                          onClick={() => void handleRestrictSingle(proc.packageId)}
                        >
                          {isRestricted
                            ? t(lang, 'Restricted', 'Đã chặn')
                            : t(lang, 'Restrict', 'Chặn ngầm')}
                        </AppleButton>
                      </div>
                    </div>
                  );
                })}
              </div>
            )}
          </AppleCard>
        </div>
  );
}
