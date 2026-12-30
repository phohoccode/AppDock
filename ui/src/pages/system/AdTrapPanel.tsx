import { useEffect, useRef, useState } from 'react';
import { Radar, Square } from 'lucide-react';
import { desktopApi } from '../../api/tauri';
import { t } from '../../lib/i18n';
import { useAppStore } from '../../store/useAppStore';
import type { ActionItemInput, PackageRowDto } from '../../types/ipc';
import { AppIcon } from '../../components/AppIcon';
import { AppleButton, AppleCard, PillBadge } from '../../components/AppleControls';

export function AdTrapPanel({
  rowByPkg,
  rowMap,
  onRequestDryRun,
  onJumpToInspect,
}: {
  rowByPkg: Map<string, PackageRowDto>;
  rowMap: Map<string, string>;
  onRequestDryRun: (items: ActionItemInput[]) => void;
  onJumpToInspect: (packageId: string) => void;
}) {
  const lang = useAppStore((s) => s.lang);
  const activeDevice = useAppStore((s) => s.activeDevice);
  const foregroundReport = useAppStore((s) => s.foregroundReport);
  const setForegroundReport = useAppStore((s) => s.setForegroundReport);
  const adTrapRunning = useAppStore((s) => s.adTrapRunning);
  const adTrapRemainingSecs = useAppStore((s) => s.adTrapRemainingSecs);
  const adTrapHits = useAppStore((s) => s.adTrapHits);
  const iconStates = useAppStore((s) => s.iconStates);
  const clearAdTrapHits = useAppStore((s) => s.clearAdTrapHits);
  const pushToast = useAppStore((s) => s.pushToast);

  const [loadingCulprit, setLoadingCulprit] = useState(false);
  const [togglingTrap, setTogglingTrap] = useState(false);
  const [lastCheckedAt, setLastCheckedAt] = useState<string | null>(null);
  const requestedIconsRef = useRef<Set<string>>(new Set());

  useEffect(() => {
    const currentIcons = useAppStore.getState().iconStates;
    const pkgs = [
      ...adTrapHits.map((h) => h.packageId),
      ...(foregroundReport?.focusedPackage ? [foregroundReport.focusedPackage] : []),
      ...(foregroundReport?.overlayWindows.map((w) => w.packageId) ?? []),
    ];
    for (const pid of pkgs) {
      const matched = rowByPkg.get(pid);
      if (!matched?.baseApkPath) continue;
      if (currentIcons[pid] || requestedIconsRef.current.has(pid)) continue;
      requestedIconsRef.current.add(pid);
      void desktopApi.requestPackageIcon(pid, matched.baseApkPath, false);
    }
  }, [adTrapHits, foregroundReport, rowByPkg]);

  const handleToggleAdTrap = async () => {
    if (!activeDevice || togglingTrap) return;
    setTogglingTrap(true);
    try {
      if (adTrapRunning) {
        await desktopApi.stopLiveAdTrap();
      } else {
        await desktopApi.startLiveAdTrap(30);
      }
    } catch (e) {
      pushToast({ level: 'error', en: String(e), vi: String(e) });
    } finally {
      setTogglingTrap(false);
    }
  };

  const handleFindAdCulprit = async () => {
    if (!activeDevice) return;
    setLoadingCulprit(true);
    try {
      const rep = await desktopApi.findPopupAdCulprit();
      setForegroundReport(rep);
      setLastCheckedAt(new Date().toLocaleTimeString([], { hour: '2-digit', minute: '2-digit', second: '2-digit' }));
      if (!rep.focusedPackage && rep.overlayWindows.length === 0) {
        pushToast({
          level: 'info',
          en: 'No active foreground app or overlay windows detected right now.',
          vi: 'Chưa phát hiện ứng dụng nổi hoặc lớp phủ quảng cáo vào lúc này.',
        });
      }
    } catch (e) {
      pushToast({ level: 'error', en: String(e), vi: String(e) });
    } finally {
      setLoadingCulprit(false);
    }
  };

  const jumpToInspect = onJumpToInspect;

  return (
        <div
          aria-label={t(lang, 'Pop-up Ad Finder', 'Tìm ứng dụng gây quảng cáo bật lên')}
          className="flex-1 min-h-0 flex flex-col overflow-hidden"
        >
          <div className="flex items-center justify-between gap-2 px-1 mb-1.5 shrink-0">
            <h2 className="type-section-label">
              {t(lang, 'Pop-up Ad Finder', 'Tìm ứng dụng gây quảng cáo bật lên')}
            </h2>
            {lastCheckedAt && (
              <span className="text-[11.5px] font-mono-code text-[var(--text-muted)] tabular-nums">
                {t(lang, `Checked ${lastCheckedAt}`, `Kiểm tra lúc ${lastCheckedAt}`)}
              </span>
            )}
          </div>
          <AppleCard padded={false} className="max-h-full flex flex-col overflow-hidden divide-y divide-[var(--border)]">
            <div className="shrink-0 px-4 py-3 flex flex-wrap items-center justify-between gap-3">
              <p className="type-footnote text-[var(--text-muted)] flex-1 min-w-[240px]">
                {t(
                  lang,
                  'Click "Watch for Ads (30s)" and use your phone normally — the moment an ad pops up, AppDock catches the exact app so you can disable or remove it.',
                  'Bấm "Theo dõi 30 giây" rồi dùng điện thoại bình thường — ngay khi quảng cáo tự hiện lên, AppDock sẽ ghi lại đúng ứng dụng gây ra để bạn tắt hoặc gỡ.',
                )}
              </p>
              <div className="flex items-center gap-1.5 shrink-0">
                <AppleButton
                  variant="secondary"
                  loading={loadingCulprit}
                  icon={<Radar size={14} className="text-[var(--text-muted)]" />}
                  onClick={() => void handleFindAdCulprit()}
                >
                  {t(lang, 'Scan Now', 'Quét ngay')}
                </AppleButton>
                <AppleButton
                  variant={adTrapRunning ? 'danger' : 'primary'}
                  loading={togglingTrap}
                  icon={adTrapRunning ? <Square size={12} /> : <Radar size={14} />}
                  onClick={() => void handleToggleAdTrap()}
                >
                  {adTrapRunning
                    ? t(lang, `Stop (${adTrapRemainingSecs}s)`, `Dừng (${adTrapRemainingSecs}s)`)
                    : t(lang, 'Watch for Ads (30s)', 'Theo dõi 30 giây')}
                </AppleButton>
              </div>
            </div>

            {(adTrapRunning || adTrapHits.length > 0) && (
              <div className="flex-1 min-h-0 px-4 py-3 flex flex-col gap-2 overflow-hidden">
                <div className="shrink-0 flex items-center justify-between gap-2">
                  <div className="flex items-center gap-2 type-footnote font-semibold text-[var(--text-primary)]">
                    {adTrapRunning && (
                      <span
                        aria-hidden="true"
                        className="w-2 h-2 rounded-full bg-[var(--danger)] animate-pulse"
                      />
                    )}
                    <span>
                      {adTrapRunning
                        ? t(
                            lang,
                            `Watching foreground & overlays (${adTrapRemainingSecs}s left)...`,
                            `Đang theo dõi màn hình & lớp phủ (còn ${adTrapRemainingSecs}s)...`,
                          )
                        : t(lang, 'Captured Ad Trap Timeline', 'Lịch sử ứng dụng vừa bật nổi')}
                    </span>
                    <span className="text-[var(--text-muted)] font-normal tabular-nums">
                      ({adTrapHits.length})
                    </span>
                  </div>
                  {adTrapHits.length > 0 && (
                    <AppleButton variant="ghost" size="compact" onClick={clearAdTrapHits}>
                      {t(lang, 'Clear', 'Xóa log')}
                    </AppleButton>
                  )}
                </div>

                {adTrapHits.length === 0 ? (
                  <p className="type-footnote text-[var(--text-muted)]">
                    {t(
                      lang,
                      'Waiting for a pop-up or foreground change on your phone...',
                      'Đang chờ quảng cáo nổi hoặc ứng dụng chuyển lên màn hình...',
                    )}
                  </p>
                ) : (
                  <div className="flex-1 min-h-0 overflow-y-auto divide-y divide-[var(--border)]">
                    {adTrapHits.map((hit, idx) => {
                      const liveRow = rowByPkg.get(hit.packageId);
                      const liveState = liveRow?.state;
                      const isInactive =
                        liveState === 'disabled' || liveState === 'uninstalledForUser';
                      return (
                        <div
                          key={`${hit.timestamp}-${hit.packageId}-${idx}`}
                          className="py-2 flex flex-wrap items-center justify-between gap-2 text-[13.5px]"
                        >
                          <div className="flex items-center gap-2.5 min-w-0 flex-1">
                            <AppIcon
                              packageId={hit.packageId}
                              friendlyName={rowMap.get(hit.packageId) ?? hit.friendlyName}
                              origin={liveRow?.origin}
                              cacheKey={
                                iconStates[hit.packageId]?.status === 'ready'
                                  ? iconStates[hit.packageId]?.cacheKey
                                  : undefined
                              }
                              size={26}
                            />
                            <div className="min-w-0 flex-1">
                              <div className="flex flex-wrap items-center gap-1.5">
                                <span className="font-mono-code text-[12px] text-[var(--text-muted)] tabular-nums">
                                  {hit.timestamp}
                                </span>
                                <span className="font-semibold text-[var(--text-primary)] truncate">
                                  {rowMap.get(hit.packageId) ?? hit.friendlyName}
                                </span>
                                <PillBadge
                                  label={
                                    hit.kind === 'overlay'
                                      ? t(lang, 'Pop-up Overlay', 'Quảng cáo nổi đè')
                                      : t(lang, 'Opened Full Screen', 'Tự bật toàn màn')
                                  }
                                  tone={hit.kind === 'overlay' ? 'warning' : 'neutral'}
                                />
                                {hit.safetyLocked && (
                                  <PillBadge label={t(lang, 'Protected', 'Được bảo vệ')} tone="danger" />
                                )}
                                {liveState === 'disabled' && (
                                  <PillBadge label={t(lang, 'Disabled', 'Đã tắt')} tone="success" />
                                )}
                                {liveState === 'uninstalledForUser' && (
                                  <PillBadge label={t(lang, 'Removed', 'Đã gỡ')} tone="success" />
                                )}
                              </div>
                              <div className="font-mono-code text-[12px] text-[var(--text-muted)] truncate">
                                {hit.packageId}
                              </div>
                            </div>
                          </div>
                          <div className="flex items-center gap-1 shrink-0">
                            <AppleButton
                              variant="ghost"
                              size="compact"
                              onClick={() => jumpToInspect(hit.packageId)}
                            >
                              {t(lang, 'Inspect', 'Xem')}
                            </AppleButton>
                            {!hit.safetyLocked && !isInactive && (
                              <>
                                <AppleButton
                                  variant="secondary"
                                  size="compact"
                                  onClick={() =>
                                    onRequestDryRun([{ packageId: hit.packageId, action: 'disable' }])
                                  }
                                >
                                  {t(lang, 'Disable', 'Tắt')}
                                </AppleButton>
                                <AppleButton
                                  variant="danger"
                                  size="compact"
                                  onClick={() =>
                                    onRequestDryRun([{ packageId: hit.packageId, action: 'remove' }])
                                  }
                                >
                                  {t(lang, 'Remove', 'Gỡ')}
                                </AppleButton>
                              </>
                            )}
                          </div>
                        </div>
                      );
                    })}
                  </div>
                )}
              </div>
            )}

            {foregroundReport && (
              <div className="px-4 py-3 flex flex-col gap-2.5">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div className="min-w-0">
                    <div className="type-footnote text-[var(--text-muted)]">
                      {t(lang, 'Currently Open App', 'Ứng dụng đang mở trên màn hình')}
                    </div>
                    <div className="text-[14.5px] font-semibold text-[var(--text-primary)]">
                      {foregroundReport.focusedPackage
                        ? (rowMap.get(foregroundReport.focusedPackage) ??
                          foregroundReport.focusedPackage)
                        : t(lang, 'None detected', 'Không phát hiện')}
                    </div>
                    {foregroundReport.focusedPackage && (
                      <div className="font-mono-code text-[12.5px] text-[var(--text-muted)] break-all">
                        {foregroundReport.focusedActivity ?? foregroundReport.focusedPackage}
                      </div>
                    )}
                  </div>
                  {foregroundReport.focusedPackage && (
                    <AppleButton
                      variant="secondary"
                      size="compact"
                      onClick={() => jumpToInspect(foregroundReport.focusedPackage!)}
                    >
                      {t(lang, 'Inspect App', 'Xem ứng dụng')}
                    </AppleButton>
                  )}
                </div>

                {foregroundReport.overlayWindows.length > 0 && (
                  <div className="pt-2 border-t border-[var(--border)] flex flex-col gap-1.5">
                    <div className="type-footnote font-semibold text-[var(--warning)]">
                      {t(lang, 'Apps Drawing Over Screen', 'Ứng dụng đang hiển thị đè màn hình')} (
                      {foregroundReport.overlayWindows.length})
                    </div>
                    {foregroundReport.overlayWindows.map((w, idx) => (
                      <div
                        key={`${w.packageId}-${idx}`}
                        className="flex flex-wrap items-center justify-between gap-2 text-[13.5px]"
                      >
                        <div className="min-w-0">
                          <span className="font-semibold text-[var(--text-primary)]">
                            {rowMap.get(w.packageId) ?? w.packageId}
                          </span>{' '}
                          <span className="font-mono-code text-[12px] text-[var(--text-muted)]">
                            ({w.packageId} · {w.windowType})
                          </span>
                        </div>
                        <AppleButton
                          variant="secondary"
                          size="compact"
                          onClick={() => jumpToInspect(w.packageId)}
                        >
                          {t(lang, 'Inspect', 'Kiểm tra')}
                        </AppleButton>
                      </div>
                    ))}
                  </div>
                )}
              </div>
            )}
          </AppleCard>
        </div>
  );
}
