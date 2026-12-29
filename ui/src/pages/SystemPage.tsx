import { useCallback, useEffect, useMemo, useState } from 'react';
import {
  Activity,
  BatteryCharging,
  Cpu,
  Gauge,
  Globe,
  HardDrive,
  Loader2,
  Power,
  Radar,
  RefreshCw,
  ShieldBan,
  Smartphone,
  Square,
} from 'lucide-react';
import { desktopApi } from '../api/tauri';
import { formatBytes, t } from '../lib/i18n';
import { useAppStore } from '../store/useAppStore';
import type { PrivateDnsMode, SystemTweakAction } from '../types/ipc';
import { AppleButton, AppleCard, AppleInput, PillBadge } from '../components/AppleControls';

function formatKb(kb: number | null | undefined): string {
  if (kb == null || kb < 0) return '-';
  return formatBytes(kb * 1024);
}

function pct(used: number | null, total: number | null): number {
  if (used == null || total == null || total <= 0) return 0;
  return Math.max(0, Math.min(100, Math.round((used / total) * 100)));
}

export function SystemPage() {
  const lang = useAppStore((s) => s.lang);
  const activeDevice = useAppStore((s) => s.activeDevice);
  const rows = useAppStore((s) => s.rows);
  const detailsCache = useAppStore((s) => s.detailsCache);
  const safetyMode = useAppStore((s) => s.safetyMode);
  const deviceHealth = useAppStore((s) => s.deviceHealth);
  const setDeviceHealth = useAppStore((s) => s.setDeviceHealth);
  const foregroundReport = useAppStore((s) => s.foregroundReport);
  const setForegroundReport = useAppStore((s) => s.setForegroundReport);
  const runningProcesses = useAppStore((s) => s.runningProcesses);
  const setRunningProcesses = useAppStore((s) => s.setRunningProcesses);
  const setTweakPlanPreview = useAppStore((s) => s.setTweakPlanPreview);
  const setFocusedPackage = useAppStore((s) => s.setFocusedPackage);
  const setInspectorOpen = useAppStore((s) => s.setInspectorOpen);
  const setActiveTab = useAppStore((s) => s.setActiveTab);
  const pushToast = useAppStore((s) => s.pushToast);

  const [loadingHealth, setLoadingHealth] = useState(false);
  const [loadingCulprit, setLoadingCulprit] = useState(false);
  const [loadingProcs, setLoadingProcs] = useState(false);
  const [restrictingPkg, setRestrictingPkg] = useState<string | null>(null);
  const [restrictedPkgs, setRestrictedPkgs] = useState<Record<string, true>>({});
  const [restrictFailedPkgs, setRestrictFailedPkgs] = useState<Record<string, string>>({});
  const [tweakBusy, setTweakBusy] = useState(false);
  const [customDns, setCustomDns] = useState('');

  const rowByPkg = useMemo(() => {
    const m = new Map<string, (typeof rows)[number]>();
    for (const r of rows) m.set(r.packageId, r);
    return m;
  }, [rows]);

  const rowMap = useMemo(() => {
    const m = new Map<string, string>();
    for (const r of rows) m.set(r.packageId, r.friendlyName);
    return m;
  }, [rows]);

  const refreshHealth = useCallback(async () => {
    if (!activeDevice) return;
    setLoadingHealth(true);
    try {
      const h = await desktopApi.probeDeviceHealth();
      setDeviceHealth(h);
    } catch (e) {
      pushToast({ level: 'error', en: String(e), vi: String(e) });
    } finally {
      setLoadingHealth(false);
    }
  }, [activeDevice, setDeviceHealth, pushToast]);

  useEffect(() => {
    if (activeDevice && !deviceHealth && !loadingHealth) {
      void refreshHealth();
    }
  }, [activeDevice, deviceHealth, loadingHealth, refreshHealth]);

  const handleFindAdCulprit = async () => {
    if (!activeDevice) return;
    setLoadingCulprit(true);
    try {
      const rep = await desktopApi.findPopupAdCulprit();
      setForegroundReport(rep);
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

  const handleLoadProcesses = async () => {
    if (!activeDevice) return;
    setLoadingProcs(true);
    try {
      const list = await desktopApi.loadRunningProcesses();
      setRunningProcesses(list);
      setRestrictFailedPkgs({});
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

  const requestTweak = async (action: SystemTweakAction) => {
    if (!activeDevice || tweakBusy) return;
    setTweakBusy(true);
    try {
      const preview = await desktopApi.buildTweakPlan(action);
      setTweakPlanPreview(preview);
    } catch (e) {
      pushToast({ level: 'error', en: String(e), vi: String(e) });
    } finally {
      setTweakBusy(false);
    }
  };

  const handleApplyDnsPreset = (mode: PrivateDnsMode, hostname: string | null) => {
    void requestTweak({ kind: 'setPrivateDns', mode, hostname });
  };

  const handleApplyCustomDns = () => {
    const host = customDns.trim();
    if (!host) return;
    void requestTweak({ kind: 'setPrivateDns', mode: 'hostname', hostname: host });
  };

  const jumpToInspect = (packageId: string) => {
    setFocusedPackage(packageId);
    setInspectorOpen(true);
    setActiveTab('apps');
  };

  const handleRestrictSingle = async (packageId: string) => {
    if (restrictingPkg) return;
    setRestrictingPkg(packageId);
    try {
      const report = await desktopApi.batchRestrictBackground({
        packageIds: [packageId],
        mode: safetyMode,
      });
      if (report.succeeded.includes(packageId)) {
        setRestrictedPkgs((prev) => ({ ...prev, [packageId]: true }));
        setRestrictFailedPkgs((prev) => {
          if (!prev[packageId]) return prev;
          const next = { ...prev };
          delete next[packageId];
          return next;
        });
        // Refresh cached package details immediately so Inspector reflects the live state
        void desktopApi.inspectPackage(packageId).catch(() => undefined);
      } else {
        const reason =
          report.failed.find((f) => f.packageId === packageId)?.reason ??
          report.blocked.find((b) => b.packageId === packageId)?.reason ??
          t(lang, 'Could not restrict background activity', 'Không thể chặn chạy ngầm');
        setRestrictFailedPkgs((prev) => ({ ...prev, [packageId]: reason }));
      }
    } catch (e) {
      pushToast({ level: 'error', en: String(e), vi: String(e) });
    } finally {
      setRestrictingPkg(null);
    }
  };

  if (!activeDevice) {
    return (
      <div className="flex-1 h-full flex flex-col items-center justify-center text-center px-6 gap-2">
        <Smartphone size={34} strokeWidth={1.6} className="text-[var(--text-muted)] mb-1" />
        <h1 className="type-title-2 text-[var(--text-primary)]">
          {t(lang, 'System', 'Hệ thống')}
        </h1>
        <p className="type-body text-[var(--text-muted)] max-w-[420px]">
          {t(
            lang,
            'Connect an Android device to check battery/RAM health, catch pop-up ad culprits, or enable Private DNS ad blocking.',
            'Kết nối điện thoại Android để xem sức khỏe pin/RAM, bắt ứng dụng gây quảng cáo nổi hoặc bật Private DNS chặn quảng cáo.',
          )}
        </p>
      </div>
    );
  }

  const memUsedKb =
    deviceHealth?.memTotalKb != null && deviceHealth?.memAvailableKb != null
      ? Math.max(0, deviceHealth.memTotalKb - deviceHealth.memAvailableKb)
      : null;
  const memPct = pct(memUsedKb, deviceHealth?.memTotalKb ?? null);

  const dataUsedKb =
    deviceHealth?.dataTotalKb != null && deviceHealth?.dataFreeKb != null
      ? Math.max(0, deviceHealth.dataTotalKb - deviceHealth.dataFreeKb)
      : null;
  const dataPct = pct(dataUsedKb, deviceHealth?.dataTotalKb ?? null);

  const activeDnsLabel =
    deviceHealth?.privateDnsMode === 'hostname' && deviceHealth.privateDnsSpecifier
      ? deviceHealth.privateDnsSpecifier
      : deviceHealth?.privateDnsMode || t(lang, 'Default', 'Mặc định');

  const animScaleLabel =
    deviceHealth?.windowAnimationScale != null
      ? `${deviceHealth.windowAnimationScale.toFixed(1)}×`
      : '-';

  return (
    <div className="flex-1 h-full overflow-y-auto px-6 py-5">
      <div className="max-w-[840px] mx-auto flex flex-col gap-5 pb-8">
        {/* Page Header with Refresh Health + Single Safe Reboot Action */}
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div>
            <h1 className="type-large-title text-[var(--text-primary)]">
              {t(lang, 'System', 'Hệ thống')}
            </h1>
            <p className="type-footnote text-[var(--text-muted)] mt-0.5">
              {activeDevice.displayName} · Android {activeDevice.androidRelease} (SDK{' '}
              {activeDevice.sdkInt})
              {deviceHealth?.securityPatch
                ? ` · ${t(lang, 'Security', 'Bản vá')} ${deviceHealth.securityPatch}`
                : ''}
            </p>
          </div>

          <div className="flex items-center gap-2">
            <AppleButton
              variant="secondary"
              disabled={tweakBusy}
              icon={<Power size={15} className="text-[var(--text-muted)]" />}
              onClick={() => void requestTweak({ kind: 'safeReboot', target: 'normal' })}
            >
              {t(lang, 'Reboot', 'Khởi động lại')}
            </AppleButton>
            <AppleButton
              variant="secondary"
              disabled={loadingHealth}
              icon={
                loadingHealth ? (
                  <Loader2 size={15} className="animate-spin text-[var(--accent)]" />
                ) : (
                  <RefreshCw size={15} className="text-[var(--text-muted)]" />
                )
              }
              onClick={() => void refreshHealth()}
            >
              {t(lang, 'Refresh Health', 'Làm mới thông số')}
            </AppleButton>
          </div>
        </div>

        {/* Section 1: Device Health */}
        <div aria-label={t(lang, 'Device Health', 'Sức khỏe thiết bị')}>
          <h2 className="type-section-label px-1 mb-1.5">
            {t(lang, 'Device Health', 'Sức khỏe thiết bị')}
          </h2>
          <AppleCard padded={false} className="divide-y divide-[var(--border)]">
            <div className="grid grid-cols-1 md:grid-cols-3 divide-y md:divide-y-0 md:divide-x divide-[var(--border)]">
              {/* Battery */}
              <div className="px-4 py-3 flex flex-col gap-1">
                <div className="flex items-center justify-between">
                  <span className="type-footnote font-semibold text-[var(--text-muted)] flex items-center gap-1.5">
                    <BatteryCharging size={13.5} className="text-[var(--success)]" />
                    {t(lang, 'Battery', 'Pin')}
                  </span>
                  <span className="text-[16.5px] font-semibold text-[var(--text-primary)] tabular-nums">
                    {deviceHealth?.batteryLevel != null ? `${deviceHealth.batteryLevel}%` : '-'}
                  </span>
                </div>
                <div className="type-footnote text-[var(--text-muted)] tabular-nums">
                  {deviceHealth?.batteryTempC != null
                    ? `${deviceHealth.batteryTempC.toFixed(1)} °C`
                    : '-'}
                  {deviceHealth?.batteryVoltageMv != null
                    ? ` · ${(deviceHealth.batteryVoltageMv / 1000).toFixed(2)} V`
                    : ''}
                </div>
                <div className="type-footnote text-[var(--text-muted)]">
                  {[deviceHealth?.batteryStatus, deviceHealth?.batteryHealth]
                    .filter(Boolean)
                    .join(' · ') || '-'}
                </div>
              </div>

              {/* RAM */}
              <div className="px-4 py-3 flex flex-col gap-1.5">
                <div className="flex items-center justify-between">
                  <span className="type-footnote font-semibold text-[var(--text-muted)] flex items-center gap-1.5">
                    <Cpu size={13.5} className="text-[var(--accent)]" />
                    RAM
                  </span>
                  <span className="text-[16px] font-semibold text-[var(--text-primary)] tabular-nums">
                    {memUsedKb != null ? `${memPct}%` : '-'}
                  </span>
                </div>
                <div className="h-[4px] w-full rounded-full bg-[var(--bg-control)] overflow-hidden">
                  <div
                    className="h-full rounded-full bg-[var(--accent)] transition-[width] duration-300"
                    style={{ width: `${memPct}%` }}
                  />
                </div>
                <div className="type-footnote text-[var(--text-muted)] tabular-nums">
                  {formatKb(memUsedKb)} / {formatKb(deviceHealth?.memTotalKb)}
                </div>
              </div>

              {/* /data Storage */}
              <div className="px-4 py-3 flex flex-col gap-1.5">
                <div className="flex items-center justify-between">
                  <span className="type-footnote font-semibold text-[var(--text-muted)] flex items-center gap-1.5">
                    <HardDrive size={13.5} className="text-[var(--warning)]" />
                    {t(lang, 'Internal Storage', 'Bộ nhớ trong')}
                  </span>
                  <span className="text-[16px] font-semibold text-[var(--text-primary)] tabular-nums">
                    {dataUsedKb != null ? `${dataPct}%` : '-'}
                  </span>
                </div>
                <div className="h-[4px] w-full rounded-full bg-[var(--bg-control)] overflow-hidden">
                  <div
                    className="h-full rounded-full bg-[var(--warning)] transition-[width] duration-300"
                    style={{ width: `${dataPct}%` }}
                  />
                </div>
                <div className="type-footnote text-[var(--text-muted)] tabular-nums">
                  {formatKb(dataUsedKb)} / {formatKb(deviceHealth?.dataTotalKb)} (
                  {formatKb(deviceHealth?.dataFreeKb)} {t(lang, 'free', 'trống')})
                </div>
              </div>
            </div>

            <div className="px-4 py-2.5 grid grid-cols-3 gap-3 text-[13px]">
              <div>
                <div className="text-[var(--text-muted)]">CPU ABI</div>
                <div className="font-mono-code text-[var(--text-primary)] mt-0.5">
                  {deviceHealth?.abi || '-'}
                </div>
              </div>
              <div>
                <div className="text-[var(--text-muted)]">{t(lang, 'Hardware', 'Phần cứng')}</div>
                <div className="font-mono-code text-[var(--text-primary)] mt-0.5">
                  {deviceHealth?.hardware || '-'}
                </div>
              </div>
              <div>
                <div className="text-[var(--text-muted)]">{t(lang, 'Display', 'Màn hình')}</div>
                <div className="font-mono-code text-[var(--text-primary)] mt-0.5">
                  {deviceHealth?.wmOverrideSize ?? deviceHealth?.wmPhysicalSize ?? '-'}
                </div>
              </div>
            </div>
          </AppleCard>
        </div>

        {/* Section 2: Popup Ad Culprit Finder */}
        <div aria-label={t(lang, 'Popup Ad Culprit Finder', 'Bắt ứng dụng gây quảng cáo')}>
          <h2 className="type-section-label px-1 mb-1.5">
            {t(lang, 'Popup Ad Culprit Finder', 'Bắt ứng dụng gây quảng cáo nổi')}
          </h2>
          <AppleCard padded={false} className="divide-y divide-[var(--border)]">
            <div className="px-4 py-3 flex flex-wrap items-center justify-between gap-3">
              <p className="type-footnote text-[var(--text-muted)] flex-1 min-w-[240px]">
                {t(
                  lang,
                  'Click the moment a pop-up ad appears on your phone to identify the exact foreground app and active overlay windows.',
                  'Bấm ngay lúc quảng cáo tự bật lên trên điện thoại để tóm chính xác ứng dụng đang chạy nổi và cửa sổ lớp phủ.',
                )}
              </p>
              <AppleButton
                variant="primary"
                disabled={loadingCulprit}
                icon={
                  loadingCulprit ? (
                    <Loader2 size={15} className="animate-spin" />
                  ) : (
                    <Radar size={15} />
                  )
                }
                onClick={() => void handleFindAdCulprit()}
              >
                {t(lang, 'Scan Now', 'Quét ngay')}
              </AppleButton>
            </div>

            {foregroundReport && (
              <div className="px-4 py-3 flex flex-col gap-2.5">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div className="min-w-0">
                    <div className="type-footnote text-[var(--text-muted)]">
                      {t(lang, 'Currently Foreground App', 'Ứng dụng đang chiếm màn hình')}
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
                      {t(lang, 'Active Overlay Windows', 'Cửa sổ lớp phủ đang chạy')} (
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

        {/* Section 3: Running Processes & RAM Monitor */}
        <div aria-label={t(lang, 'Running Processes & RAM', 'Tiến trình đang chạy & RAM')}>
          <h2 className="type-section-label px-1 mb-1.5">
            {t(lang, 'Running Processes & RAM Monitor', 'Tiến trình đang chạy & tiêu thụ RAM')}
          </h2>
          <AppleCard padded={false} className="divide-y divide-[var(--border)]">
            <div className="px-4 py-3 flex flex-wrap items-center justify-between gap-2">
              <p className="type-footnote text-[var(--text-muted)] flex-1 min-w-[240px]">
                {t(
                  lang,
                  'Top memory consumers currently running on your phone. Force stop or restrict background apps safely.',
                  'Danh sách ứng dụng đang chiếm nhiều RAM nhất. Có thể buộc dừng hoặc chặn chạy ngầm an toàn.',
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
                {t(lang, 'Scan Running RAM', 'Quét tiến trình RAM')}
              </AppleButton>
            </div>

            {runningProcesses.length > 0 && (
              <div className="divide-y divide-[var(--border)] max-h-[320px] overflow-y-auto">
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
                          <PillBadge label={proc.category} tone="neutral" />
                          {isProtected && (
                            <PillBadge label={t(lang, 'Protected', 'Được bảo vệ')} tone="danger" />
                          )}
                          {isRestricted && (
                            <PillBadge label={t(lang, 'Restricted', 'Đã chặn ngầm')} tone="success" />
                          )}
                          {!isRestricted && failReason && (
                            <PillBadge
                              label={
                                isExemptedFail
                                  ? t(lang, 'System Exempted', 'Hệ thống miễn trừ')
                                  : t(lang, 'Not Restricted', 'Chưa chặn được')
                              }
                              tone="warning"
                              title={failReason}
                            />
                          )}
                        </div>
                        <div className="font-mono-code text-[12px] text-[var(--text-muted)] truncate">
                          {proc.packageId}
                          {proc.pid != null ? ` · PID ${proc.pid}` : ''}
                        </div>
                      </div>
                      <div className="flex items-center gap-1.5 shrink-0">
                        <span className="font-mono-code text-[13px] font-semibold text-[var(--text-primary)] tabular-nums min-w-[66px] text-right mr-1">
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
                              'Restrict background execution (Safety Engine gated)',
                              'Chặn chạy ngầm (qua kiểm duyệt Safety Engine)',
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

        {/* Section 4: System Tweaks (Private DNS + UI Animation Speed) */}
        <div aria-label={t(lang, 'System Tweaks', 'Tinh chỉnh hệ thống')}>
          <h2 className="type-section-label px-1 mb-1.5">
            {t(lang, 'System Tweaks', 'Tinh chỉnh nhanh')}
          </h2>
          <AppleCard padded={false} className="divide-y divide-[var(--border)]">
            {/* Private DNS */}
            <div className="px-4 py-3 flex flex-col gap-2">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div className="flex items-center gap-1.5 type-body font-medium text-[var(--text-primary)]">
                  <Globe size={14} className="text-[var(--accent)]" />
                  <span>
                    {t(
                      lang,
                      'Private DNS (System-Wide Ad Blocking)',
                      'Private DNS (Chặn quảng cáo toàn máy)',
                    )}
                  </span>
                </div>
                <span className="font-mono-code text-[13px] text-[var(--text-muted)]">
                  {activeDnsLabel}
                </span>
              </div>
              <div className="flex flex-wrap items-center gap-1.5">
                <AppleButton
                  variant="secondary"
                  size="compact"
                  disabled={tweakBusy}
                  onClick={() => handleApplyDnsPreset('hostname', 'dns.adguard-dns.com')}
                >
                  AdGuard DNS
                </AppleButton>
                <AppleButton
                  variant="secondary"
                  size="compact"
                  disabled={tweakBusy}
                  onClick={() => handleApplyDnsPreset('hostname', 'one.one.one.one')}
                >
                  Cloudflare
                </AppleButton>
                <AppleButton
                  variant="secondary"
                  size="compact"
                  disabled={tweakBusy}
                  onClick={() => handleApplyDnsPreset('hostname', 'dns.quad9.net')}
                >
                  Quad9
                </AppleButton>
                <AppleButton
                  variant="secondary"
                  size="compact"
                  disabled={tweakBusy}
                  onClick={() => handleApplyDnsPreset('opportunistic', null)}
                >
                  {t(lang, 'Automatic', 'Tự động')}
                </AppleButton>
                <AppleButton
                  variant="secondary"
                  size="compact"
                  disabled={tweakBusy}
                  onClick={() => handleApplyDnsPreset('off', null)}
                >
                  {t(lang, 'Off', 'Tắt')}
                </AppleButton>
              </div>
              <div className="flex items-center gap-2 pt-0.5">
                <AppleInput
                  type="text"
                  mono
                  value={customDns}
                  onChange={(e) => setCustomDns(e.target.value)}
                  onClear={() => setCustomDns('')}
                  placeholder={t(
                    lang,
                    'Custom DoT hostname (e.g. abc123.dns.nextdns.io)',
                    'Tên miền Private DNS tùy chỉnh (vd: abc123.dns.nextdns.io)',
                  )}
                  aria-label={t(
                    lang,
                    'Custom Private DNS hostname',
                    'Tên miền Private DNS tùy chỉnh',
                  )}
                  containerClassName="flex-1"
                />
                <AppleButton
                  variant="secondary"
                  disabled={tweakBusy || !customDns.trim()}
                  onClick={handleApplyCustomDns}
                >
                  {t(lang, 'Set Host', 'Áp dụng')}
                </AppleButton>
              </div>
            </div>

            {/* Animation Speed (3 crisp options) */}
            <div className="px-4 py-3 flex flex-col gap-2">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div className="flex items-center gap-1.5 type-body font-medium text-[var(--text-primary)]">
                  <Gauge size={14} className="text-[var(--accent)]" />
                  <span>{t(lang, 'UI Animation Speed', 'Tốc độ hiệu ứng chuyển cảnh')}</span>
                </div>
                <span className="font-mono-code text-[13px] text-[var(--text-muted)] tabular-nums">
                  {animScaleLabel}
                </span>
              </div>
              <div className="flex flex-wrap items-center gap-1.5">
                {(
                  [
                    [0.5, t(lang, '0.5× Snappy', '0.5× Nhanh mượt')],
                    [1, t(lang, '1× Default', '1× Mặc định')],
                    [0, t(lang, '0× Off', '0× Tắt hiệu ứng')],
                  ] as Array<[number, string]>
                ).map(([scale, label]) => (
                  <AppleButton
                    key={scale}
                    variant="secondary"
                    size="compact"
                    disabled={tweakBusy}
                    onClick={() =>
                      void requestTweak({
                        kind: 'setAnimationScales',
                        window: scale,
                        transition: scale,
                        animator: scale,
                      })
                    }
                  >
                    {label}
                  </AppleButton>
                ))}
              </div>
            </div>
          </AppleCard>
        </div>
      </div>
    </div>
  );
}
