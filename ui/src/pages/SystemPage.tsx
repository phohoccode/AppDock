import { useCallback, useEffect, useMemo, useState } from 'react';
import {
  Activity,
  BatteryCharging,
  CheckCircle2,
  Cpu,
  Gauge,
  Globe,
  HardDrive,
  Loader2,
  Power,
  Radar,
  RefreshCw,
  ShieldAlert,
  ShieldBan,
  Smartphone,
  Sparkles,
  Square,
  Stethoscope,
  Trash2,
} from 'lucide-react';
import { desktopApi } from '../api/tauri';
import {
  formatBatteryHealth,
  formatBatteryStatus,
  formatBytes,
  formatPrivateDnsStatus,
  formatProcessCategory,
  t,
} from '../lib/i18n';
import { useAppStore } from '../store/useAppStore';
import type { ActionItemInput, PrivateDnsMode, SystemTweakAction } from '../types/ipc';
import { AppleButton, AppleCard, AppleCheckbox, AppleInput, PillBadge } from '../components/AppleControls';

function formatKb(kb: number | null | undefined): string {
  if (kb == null || kb < 0) return '-';
  return formatBytes(kb * 1024);
}

function pct(used: number | null, total: number | null): number {
  if (used == null || total == null || total <= 0) return 0;
  return Math.max(0, Math.min(100, Math.round((used / total) * 100)));
}

export function SystemPage({
  onRequestDryRun,
}: {
  onRequestDryRun: (items: ActionItemInput[]) => void;
}) {
  const lang = useAppStore((s) => s.lang);
  const activeDevice = useAppStore((s) => s.activeDevice);
  const rows = useAppStore((s) => s.rows);
  const detailsCache = useAppStore((s) => s.detailsCache);
  const safetyMode = useAppStore((s) => s.safetyMode);
  const deviceHealth = useAppStore((s) => s.deviceHealth);
  const setDeviceHealth = useAppStore((s) => s.setDeviceHealth);
  const deviceAudit = useAppStore((s) => s.deviceAudit);
  const setDeviceAudit = useAppStore((s) => s.setDeviceAudit);
  const auditBaselineMemKb = useAppStore((s) => s.auditBaselineMemKb);
  const auditBaselineServices = useAppStore((s) => s.auditBaselineServices);
  const setAuditBaseline = useAppStore((s) => s.setAuditBaseline);
  const foregroundReport = useAppStore((s) => s.foregroundReport);
  const setForegroundReport = useAppStore((s) => s.setForegroundReport);
  const runningProcesses = useAppStore((s) => s.runningProcesses);
  const setRunningProcesses = useAppStore((s) => s.setRunningProcesses);
  const adTrapRunning = useAppStore((s) => s.adTrapRunning);
  const adTrapRemainingSecs = useAppStore((s) => s.adTrapRemainingSecs);
  const adTrapHits = useAppStore((s) => s.adTrapHits);
  const clearAdTrapHits = useAppStore((s) => s.clearAdTrapHits);
  const restrictedPkgs = useAppStore((s) => s.restrictedPackages);
  const restrictFailedPkgs = useAppStore((s) => s.restrictFailedPackages);
  const recordRestrictBackgroundResult = useAppStore((s) => s.recordRestrictBackgroundResult);
  const setTweakPlanPreview = useAppStore((s) => s.setTweakPlanPreview);
  const setFocusedPackage = useAppStore((s) => s.setFocusedPackage);
  const setInspectorOpen = useAppStore((s) => s.setInspectorOpen);
  const setActiveTab = useAppStore((s) => s.setActiveTab);
  const pushToast = useAppStore((s) => s.pushToast);

  const [loadingHealth, setLoadingHealth] = useState(false);
  const [loadingAudit, setLoadingAudit] = useState(false);
  const [selectedHogs, setSelectedHogs] = useState<Record<string, true>>({});
  const [restrictingAllBg, setRestrictingAllBg] = useState(false);
  const [loadingCulprit, setLoadingCulprit] = useState(false);
  const [togglingTrap, setTogglingTrap] = useState(false);
  const [loadingProcs, setLoadingProcs] = useState(false);
  const [restrictingPkg, setRestrictingPkg] = useState<string | null>(null);
  const [tweakBusy, setTweakBusy] = useState(false);
  const [customDns, setCustomDns] = useState('');

  // Keep selectedHogs strictly synced whenever deviceAudit changes (e.g. after disabling apps)
  useEffect(() => {
    if (!deviceAudit) {
      setSelectedHogs({});
      return;
    }
    const validIds = new Set(deviceAudit.bloatRamHogs.map((h) => h.packageId));
    setSelectedHogs((prev) => {
      let changed = false;
      const next: Record<string, true> = {};
      for (const id of Object.keys(prev)) {
        if (validIds.has(id)) next[id] = true;
        else changed = true;
      }
      return changed ? next : prev;
    });
  }, [deviceAudit]);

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

  const handleRunAudit = async (resetBaseline = false) => {
    if (!activeDevice || loadingAudit) return;
    setLoadingAudit(true);
    try {
      const report = await desktopApi.runDeviceAudit();
      if (resetBaseline || auditBaselineMemKb === null) {
        setAuditBaseline(report.memAvailableKb, report.activeServicesCount);
      }
      setDeviceAudit(report);
      const initialSel: Record<string, true> = {};
      for (const item of report.bloatRamHogs) {
        if (item.tier === 'recommended') {
          initialSel[item.packageId] = true;
        }
      }
      setSelectedHogs(initialSel);
    } catch (e) {
      pushToast({ level: 'error', en: String(e), vi: String(e) });
    } finally {
      setLoadingAudit(false);
    }
  };

  const toggleHog = (packageId: string) => {
    setSelectedHogs((prev) => {
      const next = { ...prev };
      if (next[packageId]) delete next[packageId];
      else next[packageId] = true;
      return next;
    });
  };

  const handleReviewSelectedHogs = () => {
    if (!deviceAudit) return;
    const items: ActionItemInput[] = deviceAudit.bloatRamHogs
      .filter((h) => Boolean(selectedHogs[h.packageId]))
      .map((h) => ({ packageId: h.packageId, action: 'disable' }));
    if (items.length === 0) return;
    onRequestDryRun(items);
  };

  const handleRestrictAllDrainers = async () => {
    if (!deviceAudit || restrictingAllBg) return;
    const targets = deviceAudit.backgroundDrainers
      .map((d) => d.packageId)
      .filter((pid) => !restrictedPkgs[pid]);
    if (targets.length === 0) return;
    setRestrictingAllBg(true);
    try {
      const report = await desktopApi.batchRestrictBackground({
        packageIds: targets,
        mode: safetyMode,
      });
      recordRestrictBackgroundResult(report, { showCompletionModal: true });
    } catch (e) {
      pushToast({ level: 'error', en: String(e), vi: String(e) });
    } finally {
      setRestrictingAllBg(false);
    }
  };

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
      recordRestrictBackgroundResult(report, { showCompletionModal: false });
      if (report.succeeded.includes(packageId)) {
        // Refresh cached package details immediately so Inspector reflects the live state
        void desktopApi.inspectPackage(packageId).catch(() => undefined);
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

  const activeDnsLabel = formatPrivateDnsStatus(
    deviceHealth?.privateDnsMode,
    deviceHealth?.privateDnsSpecifier,
    lang,
  );

  const animScaleLabel =
    deviceHealth?.windowAnimationScale != null
      ? `${deviceHealth.windowAnimationScale.toFixed(1)}×`
      : '-';

  const maxProcPss = useMemo(
    () => runningProcesses.slice(0, 25).reduce((m, p) => Math.max(m, p.pssKb), 1),
    [runningProcesses],
  );

  return (
    <div className="flex-1 h-full overflow-y-auto px-6 py-5 bg-[var(--bg-canvas)]">
      <div className="max-w-[860px] mx-auto flex flex-col gap-5 pb-8">
        {/* Page Header with Refresh Health + Single Safe Reboot Action */}
        <div className="flex flex-wrap items-center justify-between gap-2 pb-1">
          <div>
            <h1 className="type-large-title text-[var(--text-primary)]">
              {t(lang, 'System', 'Hệ thống')}
            </h1>
            <p className="type-footnote text-[var(--text-muted)] mt-0.5 tabular-nums">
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

        {/* Section 0: Phone Speed & Cleanup Check */}
        <div aria-label={t(lang, 'Phone Speed & Cleanup Check', 'Kiểm tra máy chậm & dọn nhanh')}>
          <h2 className="type-section-label px-1 mb-1.5">
            {t(lang, 'Phone Speed & Cleanup Check', 'Kiểm tra máy chậm & dọn nhanh')}
          </h2>
          <AppleCard padded={false} className="divide-y divide-[var(--border)]">
            <div className="px-4 py-3 flex flex-wrap items-center justify-between gap-3">
              <div className="flex items-start gap-2.5 flex-1 min-w-[240px]">
                <Stethoscope size={16} className="text-[var(--accent)] shrink-0 mt-0.5" />
                <div className="min-w-0">
                  <div className="type-body font-medium text-[var(--text-primary)]">
                    {t(
                      lang,
                      'Find what slows down your phone or drains battery',
                      'Tìm nguyên nhân làm máy chậm hoặc nhanh hết pin',
                    )}
                  </div>
                  <p className="type-footnote text-[var(--text-muted)] mt-0.5">
                    {t(
                      lang,
                      'Finds preinstalled apps using RAM, hidden ad apps, and heavy background apps. You always review before applying.',
                      'Tự động tìm ứng dụng cài sẵn đang ngốn RAM, app quảng cáo ẩn và app chạy nền nặng. Bạn luôn được xem lại trước khi áp dụng.',
                    )}
                  </p>
                </div>
              </div>
              <div className="flex items-center gap-1.5 shrink-0">
                {deviceAudit && (
                  <AppleButton
                    variant="secondary"
                    disabled={loadingAudit}
                    icon={
                      loadingAudit ? (
                        <Loader2 size={14} className="animate-spin text-[var(--accent)]" />
                      ) : (
                        <RefreshCw size={14} className="text-[var(--text-muted)]" />
                      )
                    }
                    onClick={() => void handleRunAudit(false)}
                  >
                    {t(lang, 'Re-check Impact', 'Đo lại hiệu quả')}
                  </AppleButton>
                )}
                <AppleButton
                  variant={deviceAudit && deviceAudit.bloatRamHogs.length > 0 ? 'secondary' : 'primary'}
                  disabled={loadingAudit}
                  icon={
                    loadingAudit ? (
                      <Loader2 size={14} className="animate-spin" />
                    ) : (
                      <Sparkles size={14} />
                    )
                  }
                  onClick={() => void handleRunAudit(true)}
                >
                  {loadingAudit
                    ? t(lang, 'Diagnosing...', 'Đang chẩn đoán...')
                    : t(lang, 'Diagnose Phone', 'Chẩn đoán máy')}
                </AppleButton>
              </div>
            </div>

            {deviceAudit && (() => {
              const selectedHogCount = deviceAudit.bloatRamHogs.filter(
                (h) => Boolean(selectedHogs[h.packageId]),
              ).length;
              const memDeltaKb =
                auditBaselineMemKb !== null && deviceAudit.memAvailableKb !== null
                  ? deviceAudit.memAvailableKb - auditBaselineMemKb
                  : null;
              const svcDelta =
                auditBaselineServices !== null
                  ? deviceAudit.activeServicesCount - auditBaselineServices
                  : null;
              const showImpactDelta =
                (memDeltaKb !== null && Math.abs(memDeltaKb) >= 1024) ||
                (svcDelta !== null && svcDelta !== 0);
              const totalFindings =
                deviceAudit.bloatRamHogs.length +
                deviceAudit.adwareSuspects.length +
                deviceAudit.backgroundDrainers.length;

              return (
                <>
                  {/* Summary + Optional Before -> After Impact Banner */}
                  <div className="px-4 py-2.5 bg-[var(--bg-elevated)]/70 flex flex-wrap items-center justify-between gap-2 text-[12.5px]">
                    <div className="flex flex-wrap items-center gap-4 tabular-nums text-[var(--text-muted)]">
                      <span>
                        {t(lang, 'Free RAM', 'RAM trống')}:{' '}
                        <strong className="font-mono-code text-[12.5px] font-semibold text-[var(--text-primary)]">
                          {formatKb(deviceAudit.memAvailableKb)}
                        </strong>
                      </span>
                      <span>
                        {t(lang, 'Background tasks', 'Tác vụ nền')}:{' '}
                        <strong className="font-mono-code text-[12.5px] font-semibold text-[var(--text-primary)]">
                          {deviceAudit.activeServicesCount}
                        </strong>
                      </span>
                      {deviceAudit.totalReclaimableKb > 0 && (
                        <span>
                          {t(lang, 'Reclaimable', 'Có thể giải phóng')}:{' '}
                          <strong className="font-mono-code text-[12.5px] font-semibold text-[var(--accent-text)]">
                            ~{(deviceAudit.totalReclaimableKb / 1024).toFixed(0)} MB
                          </strong>
                        </span>
                      )}
                    </div>
                    {showImpactDelta && (
                      <div className="inline-flex items-center gap-2 font-medium tabular-nums">
                        {memDeltaKb !== null && Math.abs(memDeltaKb) >= 1024 && (
                          <PillBadge
                            label={`${t(lang, 'Free RAM', 'RAM trống')}: ${formatKb(auditBaselineMemKb)} → ${formatKb(deviceAudit.memAvailableKb)} (${memDeltaKb > 0 ? '+' : ''}${(memDeltaKb / 1024).toFixed(0)} MB)`}
                            tone={memDeltaKb > 0 ? 'success' : 'neutral'}
                          />
                        )}
                        {svcDelta !== null && svcDelta !== 0 && (
                          <PillBadge
                            label={`${t(lang, 'Tasks', 'Tác vụ nền')}: ${auditBaselineServices} → ${deviceAudit.activeServicesCount} (${svcDelta > 0 ? '+' : ''}${svcDelta})`}
                            tone={svcDelta < 0 ? 'success' : 'neutral'}
                          />
                        )}
                      </div>
                    )}
                  </div>

                  {totalFindings === 0 ? (
                    <div className="px-4 py-3 flex items-center gap-2 text-[13.5px] text-[var(--success)]">
                      <CheckCircle2 size={15} className="shrink-0" />
                      <span>
                        {t(
                          lang,
                          'Your phone looks clean — no unnecessary RAM hogs or hidden ad apps found.',
                          'Điện thoại đang gọn gàng — không phát hiện ứng dụng cài sẵn ngốn RAM hay app quảng cáo ẩn nào.',
                        )}
                      </span>
                    </div>
                  ) : (
                    <>
                      {/* Group 1: Preinstalled Apps Using RAM */}
                      {deviceAudit.bloatRamHogs.length > 0 && (
                        <div className="px-4 py-3 flex flex-col gap-2">
                          <div className="flex flex-wrap items-center justify-between gap-2">
                            <div className="type-subheadline font-semibold text-[var(--text-primary)]">
                              {t(lang, 'Preinstalled Apps Using RAM', 'Ứng dụng cài sẵn đang ngốn RAM')} (
                              {deviceAudit.bloatRamHogs.length})
                            </div>
                            <AppleButton
                              variant="primary"
                              size="compact"
                              disabled={selectedHogCount === 0}
                              onClick={handleReviewSelectedHogs}
                            >
                              {t(
                                lang,
                                `Review & Disable (${selectedHogCount})`,
                                `Tắt ${selectedHogCount} ứng dụng đã chọn...`,
                              )}
                            </AppleButton>
                          </div>
                          <div className="divide-y divide-[var(--border)]">
                            {deviceAudit.bloatRamHogs.map((item) => (
                              <div
                                key={item.packageId}
                                className="py-2 flex flex-wrap items-center justify-between gap-2 text-[13.5px]"
                              >
                                <div className="flex items-start gap-2.5 min-w-0 flex-1">
                                  <AppleCheckbox
                                    size="sm"
                                    checked={Boolean(selectedHogs[item.packageId])}
                                    onChange={() => toggleHog(item.packageId)}
                                    label=""
                                    aria-label={item.friendlyName}
                                    className="mt-0.5"
                                  />
                                  <div className="min-w-0 flex-1">
                                    <div className="flex flex-wrap items-center gap-1.5">
                                      <span className="font-semibold text-[var(--text-primary)] truncate">
                                        {item.friendlyName}
                                      </span>
                                      <PillBadge
                                        label={
                                          item.tier === 'recommended'
                                            ? t(lang, 'Safe', 'Nên dọn')
                                            : t(lang, 'Optional', 'Tùy chọn')
                                        }
                                        tone={item.tier === 'recommended' ? 'success' : 'neutral'}
                                      />
                                      {item.hasBackgroundService && (
                                        <PillBadge
                                          label={t(lang, 'Background', 'Đang chạy nền')}
                                          tone="warning"
                                        />
                                      )}
                                    </div>
                                    <div className="type-footnote text-[var(--text-muted)] truncate">
                                      {lang === 'vi' ? item.reasonVi : item.reasonEn}
                                    </div>
                                  </div>
                                </div>
                                <div className="flex items-center gap-1.5 shrink-0">
                                  <span className="font-mono-code text-[12.5px] font-semibold text-[var(--text-primary)] tabular-nums">
                                    {(item.pssKb / 1024).toFixed(1)} MB
                                  </span>
                                  <AppleButton
                                    variant="ghost"
                                    size="compact"
                                    onClick={() => jumpToInspect(item.packageId)}
                                  >
                                    {t(lang, 'Inspect', 'Xem')}
                                  </AppleButton>
                                </div>
                              </div>
                            ))}
                          </div>
                        </div>
                      )}

                      {/* Group 2: Adware / Hidden Suspects */}
                      {deviceAudit.adwareSuspects.length > 0 && (
                        <div className="px-4 py-3 flex flex-col gap-2">
                          <div className="flex items-center gap-1.5 type-subheadline font-semibold text-[var(--warning)]">
                            <ShieldAlert size={14} />
                            <span>
                              {t(lang, 'Adware / Hidden App Suspects', 'Ứng dụng nghi ngờ quảng cáo / ẩn')} (
                              {deviceAudit.adwareSuspects.length})
                            </span>
                          </div>
                          <div className="divide-y divide-[var(--border)]">
                            {deviceAudit.adwareSuspects.map((item) => (
                              <div
                                key={item.packageId}
                                className="py-2 flex flex-wrap items-center justify-between gap-2 text-[13.5px]"
                              >
                                <div className="min-w-0 flex-1">
                                  <div className="font-semibold text-[var(--text-primary)] truncate">
                                    {item.friendlyName}{' '}
                                    <span className="font-mono-code font-normal text-[12px] text-[var(--text-muted)]">
                                      ({item.packageId})
                                    </span>
                                  </div>
                                  <div className="type-footnote text-[var(--text-muted)]">
                                    {lang === 'vi' ? item.reasonVi : item.reasonEn}
                                  </div>
                                </div>
                                <div className="flex items-center gap-1.5 shrink-0">
                                  <AppleButton
                                    variant="ghost"
                                    size="compact"
                                    onClick={() => jumpToInspect(item.packageId)}
                                  >
                                    {t(lang, 'Inspect', 'Xem')}
                                  </AppleButton>
                                  <AppleButton
                                    variant="danger"
                                    size="compact"
                                    icon={<Trash2 size={12} />}
                                    onClick={() =>
                                      onRequestDryRun([
                                        { packageId: item.packageId, action: 'remove' },
                                      ])
                                    }
                                  >
                                    {t(lang, 'Remove...', 'Gỡ...')}
                                  </AppleButton>
                                </div>
                              </div>
                            ))}
                          </div>
                        </div>
                      )}

                      {/* Group 3: Heavy Background Drainers */}
                      {deviceAudit.backgroundDrainers.length > 0 && (
                        <div className="px-4 py-3 flex flex-col gap-2">
                          <div className="flex flex-wrap items-center justify-between gap-2">
                            <div className="type-subheadline font-semibold text-[var(--text-primary)]">
                              {t(lang, 'Heavy Background Drainers', 'Ứng dụng chạy ngầm nặng')} (
                              {deviceAudit.backgroundDrainers.length})
                            </div>
                            <AppleButton
                              variant="secondary"
                              size="compact"
                              disabled={restrictingAllBg}
                              icon={
                                restrictingAllBg ? (
                                  <Loader2 size={12} className="animate-spin text-[var(--accent)]" />
                                ) : (
                                  <ShieldBan size={12} className="text-[var(--warning)]" />
                                )
                              }
                              onClick={() => void handleRestrictAllDrainers()}
                            >
                              {t(
                                lang,
                                `Restrict All (${deviceAudit.backgroundDrainers.length})`,
                                `Chặn ngầm tất cả (${deviceAudit.backgroundDrainers.length})`,
                              )}
                            </AppleButton>
                          </div>
                          <div className="divide-y divide-[var(--border)]">
                            {deviceAudit.backgroundDrainers.map((item) => {
                              const isRestricted = Boolean(restrictedPkgs[item.packageId]);
                              return (
                                <div
                                  key={item.packageId}
                                  className="py-2 flex flex-wrap items-center justify-between gap-2 text-[13.5px]"
                                >
                                  <div className="min-w-0 flex-1">
                                    <div className="flex flex-wrap items-center gap-1.5">
                                      <span className="font-semibold text-[var(--text-primary)] truncate">
                                        {item.friendlyName}
                                      </span>
                                      {isRestricted && (
                                        <PillBadge
                                          label={t(lang, 'Restricted', 'Đã chặn ngầm')}
                                          tone="success"
                                        />
                                      )}
                                    </div>
                                    <div className="type-footnote text-[var(--text-muted)] truncate">
                                      {lang === 'vi' ? item.reasonVi : item.reasonEn}
                                    </div>
                                  </div>
                                  <div className="flex items-center gap-1.5 shrink-0">
                                    <span className="font-mono-code text-[12.5px] font-semibold text-[var(--text-primary)] tabular-nums">
                                      {(item.pssKb / 1024).toFixed(1)} MB
                                    </span>
                                    <AppleButton
                                      variant={isRestricted ? 'toggle' : 'secondary'}
                                      active={isRestricted}
                                      size="compact"
                                      disabled={Boolean(restrictingPkg) || restrictingAllBg}
                                      onClick={() => void handleRestrictSingle(item.packageId)}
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
                        </div>
                      )}
                    </>
                  )}
                </>
              );
            })()}
          </AppleCard>
        </div>

        {/* Section 1: Device Health */}
        <div aria-label={t(lang, 'Device Health', 'Sức khỏe thiết bị')}>
          <h2 className="type-section-label px-1 mb-1.5">
            {t(lang, 'Device Health', 'Sức khỏe thiết bị')}
          </h2>
          <AppleCard padded={false} className="divide-y divide-[var(--hairline)]">
            <div className="grid grid-cols-1 md:grid-cols-3 divide-y md:divide-y-0 md:divide-x divide-[var(--hairline)]">
              {/* Battery */}
              <div className="px-4 py-3.5 flex flex-col gap-1.5">
                <div className="flex items-center justify-between">
                  <span className="type-footnote font-medium text-[var(--text-muted)] flex items-center gap-1.5">
                    <BatteryCharging size={14} className="text-[var(--success)]" />
                    {t(lang, 'Battery', 'Pin')}
                  </span>
                  <span className="font-mono-code text-[18px] font-semibold text-[var(--text-primary)] tabular-nums">
                    {deviceHealth?.batteryLevel != null ? `${deviceHealth.batteryLevel}%` : '—'}
                  </span>
                </div>
                <div className="h-[3px] w-full rounded-full bg-[var(--bg-control)] overflow-hidden">
                  <div
                    className="h-full rounded-full bg-[var(--success)] transition-[width] duration-300"
                    style={{ width: `${Math.max(0, Math.min(100, deviceHealth?.batteryLevel ?? 0))}%` }}
                  />
                </div>
                <div className="flex items-center justify-between gap-2 type-footnote text-[var(--text-muted)] tabular-nums">
                  <span>
                    {deviceHealth?.batteryTempC != null
                      ? `${deviceHealth.batteryTempC.toFixed(1)} °C`
                      : '—'}
                    {deviceHealth?.batteryVoltageMv != null
                      ? ` · ${(deviceHealth.batteryVoltageMv / 1000).toFixed(2)} V`
                      : ''}
                  </span>
                  <span className="truncate">
                    {[
                      formatBatteryStatus(deviceHealth?.batteryStatus, lang),
                      formatBatteryHealth(deviceHealth?.batteryHealth, lang),
                    ]
                      .filter(Boolean)
                      .join(' · ') || '—'}
                  </span>
                </div>
              </div>

              {/* RAM */}
              <div className="px-4 py-3.5 flex flex-col gap-1.5">
                <div className="flex items-center justify-between">
                  <span className="type-footnote font-medium text-[var(--text-muted)] flex items-center gap-1.5">
                    <Cpu size={14} className="text-[var(--accent-bright)]" />
                    RAM
                  </span>
                  <span className="font-mono-code text-[18px] font-semibold text-[var(--text-primary)] tabular-nums">
                    {memUsedKb != null ? `${memPct}%` : '—'}
                  </span>
                </div>
                <div className="h-[3px] w-full rounded-full bg-[var(--bg-control)] overflow-hidden">
                  <div
                    className="h-full rounded-full bg-[var(--accent-bright)] transition-[width] duration-300"
                    style={{ width: `${memPct}%` }}
                  />
                </div>
                <div className="font-mono-code text-[11.5px] text-[var(--text-muted)] tabular-nums">
                  {formatKb(memUsedKb)} / {formatKb(deviceHealth?.memTotalKb)}
                </div>
              </div>

              {/* /data Storage */}
              <div className="px-4 py-3.5 flex flex-col gap-1.5">
                <div className="flex items-center justify-between">
                  <span className="type-footnote font-medium text-[var(--text-muted)] flex items-center gap-1.5">
                    <HardDrive size={14} className="text-[var(--warning)]" />
                    {t(lang, 'Internal Storage', 'Bộ nhớ trong')}
                  </span>
                  <span className="font-mono-code text-[18px] font-semibold text-[var(--text-primary)] tabular-nums">
                    {dataUsedKb != null ? `${dataPct}%` : '—'}
                  </span>
                </div>
                <div className="h-[3px] w-full rounded-full bg-[var(--bg-control)] overflow-hidden">
                  <div
                    className="h-full rounded-full bg-[var(--warning)] transition-[width] duration-300"
                    style={{ width: `${dataPct}%` }}
                  />
                </div>
                <div className="font-mono-code text-[11.5px] text-[var(--text-muted)] tabular-nums">
                  {formatKb(dataUsedKb)} / {formatKb(deviceHealth?.dataTotalKb)} (
                  {formatKb(deviceHealth?.dataFreeKb)} {t(lang, 'free', 'trống')})
                </div>
              </div>
            </div>

            <div className="px-4 py-2.5 grid grid-cols-3 gap-3 text-[13px]">
              <div>
                <div className="text-[var(--text-muted)]">
                  {t(lang, 'Chip Architecture', 'Kiến trúc chip')}
                </div>
                <div className="font-mono-code text-[var(--text-primary)] mt-0.5">
                  {deviceHealth?.abi || '-'}
                </div>
              </div>
              <div>
                <div className="text-[var(--text-muted)]">
                  {t(lang, 'Processor', 'Chip xử lý')}
                </div>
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

        {/* Section 2: Pop-up Ad Finder */}
        <div aria-label={t(lang, 'Pop-up Ad Finder', 'Tìm ứng dụng gây quảng cáo bật lên')}>
          <h2 className="type-section-label px-1 mb-1.5">
            {t(lang, 'Pop-up Ad Finder', 'Tìm ứng dụng gây quảng cáo bật lên')}
          </h2>
          <AppleCard padded={false} className="divide-y divide-[var(--border)]">
            <div className="px-4 py-3 flex flex-wrap items-center justify-between gap-3">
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
                  disabled={loadingCulprit}
                  icon={
                    loadingCulprit ? (
                      <Loader2 size={14} className="animate-spin text-[var(--accent)]" />
                    ) : (
                      <Radar size={14} className="text-[var(--text-muted)]" />
                    )
                  }
                  onClick={() => void handleFindAdCulprit()}
                >
                  {t(lang, 'Scan Now', 'Quét ngay')}
                </AppleButton>
                <AppleButton
                  variant={adTrapRunning ? 'danger' : 'primary'}
                  disabled={togglingTrap}
                  icon={
                    adTrapRunning ? (
                      <Square size={12} />
                    ) : (
                      <Radar size={14} />
                    )
                  }
                  onClick={() => void handleToggleAdTrap()}
                >
                  {adTrapRunning
                    ? t(lang, `Stop (${adTrapRemainingSecs}s)`, `Dừng (${adTrapRemainingSecs}s)`)
                    : t(lang, 'Watch for Ads (30s)', 'Theo dõi 30 giây')}
                </AppleButton>
              </div>
            </div>

            {(adTrapRunning || adTrapHits.length > 0) && (
              <div className="px-4 py-3 flex flex-col gap-2">
                <div className="flex items-center justify-between gap-2">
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
                  <div className="divide-y divide-[var(--border)] max-h-[240px] overflow-y-auto">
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

        {/* Section 3: Apps Using the Most RAM */}
        <div aria-label={t(lang, 'Apps Using the Most RAM', 'Ứng dụng đang dùng nhiều RAM nhất')}>
          <h2 className="type-section-label px-1 mb-1.5">
            {t(lang, 'Apps Using the Most RAM', 'Ứng dụng đang dùng nhiều RAM nhất')}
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
                {t(lang, 'Scan Running RAM', 'Quét ứng dụng ngốn RAM')}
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
                      'System-Wide Ad Blocking (Private DNS)',
                      'Chặn quảng cáo toàn máy (Private DNS)',
                    )}
                  </span>
                </div>
                <span className="font-mono-code text-[13px] text-[var(--text-muted)]">
                  {activeDnsLabel}
                </span>
              </div>
              <div className="flex flex-wrap items-center gap-1.5">
                {(
                  [
                    ['hostname', 'dns.adguard-dns.com', 'AdGuard DNS'],
                    ['hostname', 'one.one.one.one', 'Cloudflare'],
                    ['hostname', 'dns.quad9.net', 'Quad9'],
                    ['opportunistic', null, t(lang, 'Automatic', 'Tự động')],
                    ['off', null, t(lang, 'Off', 'Tắt')],
                  ] as Array<[PrivateDnsMode, string | null, string]>
                ).map(([mode, host, label]) => {
                  const isActive =
                    mode === 'hostname'
                      ? deviceHealth?.privateDnsMode === 'hostname' &&
                        deviceHealth?.privateDnsSpecifier === host
                      : deviceHealth?.privateDnsMode === mode;
                  return (
                    <AppleButton
                      key={label}
                      variant={isActive ? 'toggle' : 'secondary'}
                      active={isActive}
                      aria-pressed={isActive}
                      size="compact"
                      disabled={tweakBusy}
                      onClick={() => handleApplyDnsPreset(mode, host)}
                    >
                      {label}
                    </AppleButton>
                  );
                })}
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
                    'Custom DNS server (e.g. abc123.dns.nextdns.io)',
                    'Nhập máy chủ DNS riêng (vd: abc123.dns.nextdns.io)',
                  )}
                  aria-label={t(
                    lang,
                    'Custom DNS server',
                    'Nhập máy chủ DNS riêng',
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
                  <span>{t(lang, 'Screen Animation Speed', 'Tốc độ hiệu ứng màn hình')}</span>
                </div>
                <span className="font-mono-code text-[13px] text-[var(--text-muted)] tabular-nums">
                  {animScaleLabel}
                </span>
              </div>
              <div className="flex flex-wrap items-center gap-1.5">
                {(
                  [
                    [0.5, t(lang, '0.5× Faster', '0.5× Nhanh hơn')],
                    [1, t(lang, '1× Default', '1× Mặc định')],
                    [0, t(lang, '0× Off', '0× Tắt hiệu ứng')],
                  ] as Array<[number, string]>
                ).map(([scale, label]) => {
                  const isActive =
                    deviceHealth?.windowAnimationScale != null &&
                    Math.abs(deviceHealth.windowAnimationScale - scale) < 0.05;
                  return (
                    <AppleButton
                      key={scale}
                      variant={isActive ? 'toggle' : 'secondary'}
                      active={isActive}
                      aria-pressed={isActive}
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
                  );
                })}
              </div>
            </div>
          </AppleCard>
        </div>
      </div>
    </div>
  );
}
