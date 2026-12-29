import { useCallback, useEffect, useMemo, useState } from 'react';
import {
  Activity,
  BatteryCharging,
  Camera,
  Cpu,
  Gauge,
  Globe,
  HardDrive,
  Loader2,
  Monitor,
  Power,
  Radar,
  RefreshCw,
  RotateCcw,
  ShieldBan,
  Smartphone,
  Square,
  Zap,
} from 'lucide-react';
import { desktopApi } from '../api/tauri';
import { formatBytes, t } from '../lib/i18n';
import { useAppStore } from '../store/useAppStore';
import type { PrivateDnsMode, RebootTarget, SystemTweakAction } from '../types/ipc';
import { AppleButton, PillBadge } from '../components/AppleControls';

function formatKb(kb: number | null | undefined): string {
  if (kb == null || kb < 0) return '—';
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
  const [tweakBusy, setTweakBusy] = useState(false);
  const [screenshotBusy, setScreenshotBusy] = useState(false);
  const [customDns, setCustomDns] = useState('');
  const [dpiInput, setDpiInput] = useState('');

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
      if (h.wmOverrideDensity ?? h.wmPhysicalDensity) {
        setDpiInput(String(h.wmOverrideDensity ?? h.wmPhysicalDensity));
      }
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

  const handleApplyDpi = () => {
    const parsed = Number.parseInt(dpiInput.trim(), 10);
    if (!Number.isFinite(parsed) || parsed < 160 || parsed > 640) {
      pushToast({
        level: 'error',
        en: 'Enter a safe DPI value between 160 and 640.',
        vi: 'Vui lòng nhập mức DPI an toàn từ 160 đến 640.',
      });
      return;
    }
    void requestTweak({ kind: 'setDisplayDensity', dpi: parsed });
  };

  const handleScreenshot = async () => {
    if (!activeDevice || screenshotBusy) return;
    setScreenshotBusy(true);
    try {
      const stamp = new Date().toISOString().replace(/[:.]/g, '-').slice(0, 19);
      const path = await desktopApi.savePngFile(`appdock-screen-${stamp}.png`);
      if (path) {
        await desktopApi.captureDeviceScreenshot(path);
      }
    } catch (e) {
      pushToast({ level: 'error', en: String(e), vi: String(e) });
    } finally {
      setScreenshotBusy(false);
    }
  };

  const jumpToInspect = (packageId: string) => {
    setFocusedPackage(packageId);
    setInspectorOpen(true);
    setActiveTab('apps');
  };

  const handleRestrictSingle = async (packageId: string) => {
    try {
      await desktopApi.batchRestrictBackground({
        packageIds: [packageId],
        mode: safetyMode,
      });
    } catch (e) {
      pushToast({ level: 'error', en: String(e), vi: String(e) });
    }
  };

  if (!activeDevice) {
    return (
      <div className="flex-1 h-full flex flex-col items-center justify-center text-center px-6 gap-2">
        <Smartphone size={36} strokeWidth={1.6} className="text-[var(--text-muted)] mb-1" />
        <h1 className="type-title-2 text-[var(--text-primary)]">
          {t(lang, 'System Power Tools', 'Công cụ hệ thống')}
        </h1>
        <p className="type-body text-[var(--text-muted)] max-w-[420px]">
          {t(
            lang,
            'Connect an Android device to inspect battery/RAM health, catch pop-up ad culprits, or apply safety-gated system tweaks.',
            'Kết nối điện thoại Android để xem sức khỏe pin/RAM, bắt ứng dụng gây quảng cáo nổi hoặc tinh chỉnh hệ thống an toàn.',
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
      ? `${deviceHealth.windowAnimationScale.toFixed(1)}× / ${(deviceHealth.transitionAnimationScale ?? 1).toFixed(1)}× / ${(deviceHealth.animatorDurationScale ?? 1).toFixed(1)}×`
      : '—';

  return (
    <div className="flex-1 h-full overflow-y-auto px-6 py-5">
      <div className="max-w-[900px] mx-auto flex flex-col gap-5 pb-8">
        {/* Page Header */}
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div>
            <h1 className="type-large-title text-[var(--text-primary)]">
              {t(lang, 'System', 'Hệ thống')}
            </h1>
            <p className="type-subheadline text-[var(--text-muted)] mt-0.5">
              {activeDevice.displayName} · Android {activeDevice.androidRelease} (SDK{' '}
              {activeDevice.sdkInt})
            </p>
          </div>

          <AppleButton
            variant="secondary"
            disabled={loadingHealth}
            icon={
              loadingHealth ? (
                <Loader2 size={14} className="animate-spin text-[var(--accent)]" />
              ) : (
                <RefreshCw size={14} className="text-[var(--text-muted)]" />
              )
            }
            onClick={() => void refreshHealth()}
          >
            {t(lang, 'Refresh Health', 'Làm mới thông số')}
          </AppleButton>
        </div>

        {/* Section 1: Device Health */}
        <section
          aria-label={t(lang, 'Device Health', 'Sức khỏe thiết bị')}
          className="rounded-[var(--radius-panel)] apple-card-specular border p-4 flex flex-col gap-4"
        >
          <div className="flex items-center justify-between gap-2">
            <div className="flex items-center gap-2">
              <Activity size={16} className="text-[var(--accent)]" />
              <h2 className="type-title-3 text-[var(--text-primary)]">
                {t(lang, 'Device Health', 'Sức khỏe thiết bị')}
              </h2>
            </div>
            {deviceHealth?.securityPatch && (
              <PillBadge
                label={`${t(lang, 'Security', 'Bản vá')} ${deviceHealth.securityPatch}`}
                tone="neutral"
              />
            )}
          </div>

          <div className="grid grid-cols-1 md:grid-cols-3 gap-3">
            {/* Battery */}
            <div className="rounded-[var(--radius-inner)] bg-[var(--bg-surface)] border border-[var(--border)] p-3 flex flex-col gap-1.5">
              <div className="flex items-center justify-between">
                <span className="type-footnote font-semibold text-[var(--text-muted)] flex items-center gap-1.5">
                  <BatteryCharging size={14} className="text-[var(--success)]" />
                  {t(lang, 'Battery', 'Pin')}
                </span>
                <span className="text-[16px] font-semibold text-[var(--text-primary)] tabular-nums">
                  {deviceHealth?.batteryLevel != null ? `${deviceHealth.batteryLevel}%` : '—'}
                </span>
              </div>
              <div className="type-footnote text-[var(--text-muted)] tabular-nums">
                {deviceHealth?.batteryTempC != null ? `${deviceHealth.batteryTempC.toFixed(1)} °C` : '—'}
                {deviceHealth?.batteryVoltageMv != null
                  ? ` · ${(deviceHealth.batteryVoltageMv / 1000).toFixed(2)} V`
                  : ''}
              </div>
              <div className="type-footnote text-[var(--text-muted)]">
                {[deviceHealth?.batteryStatus, deviceHealth?.batteryHealth]
                  .filter(Boolean)
                  .join(' · ') || '—'}
              </div>
            </div>

            {/* RAM */}
            <div className="rounded-[var(--radius-inner)] bg-[var(--bg-surface)] border border-[var(--border)] p-3 flex flex-col gap-1.5">
              <div className="flex items-center justify-between">
                <span className="type-footnote font-semibold text-[var(--text-muted)] flex items-center gap-1.5">
                  <Cpu size={14} className="text-[var(--accent)]" />
                  RAM
                </span>
                <span className="text-[15px] font-semibold text-[var(--text-primary)] tabular-nums">
                  {memUsedKb != null ? `${memPct}%` : '—'}
                </span>
              </div>
              <div className="h-1.5 w-full rounded-full bg-[var(--bg-control)] overflow-hidden">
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
            <div className="rounded-[var(--radius-inner)] bg-[var(--bg-surface)] border border-[var(--border)] p-3 flex flex-col gap-1.5">
              <div className="flex items-center justify-between">
                <span className="type-footnote font-semibold text-[var(--text-muted)] flex items-center gap-1.5">
                  <HardDrive size={14} className="text-[var(--warning)]" />
                  {t(lang, 'Internal Storage', 'Bộ nhớ trong')}
                </span>
                <span className="text-[15px] font-semibold text-[var(--text-primary)] tabular-nums">
                  {dataUsedKb != null ? `${dataPct}%` : '—'}
                </span>
              </div>
              <div className="h-1.5 w-full rounded-full bg-[var(--bg-control)] overflow-hidden">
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

          <div className="grid grid-cols-2 sm:grid-cols-4 gap-2 pt-2 border-t border-[var(--border)] text-[12px]">
            <div>
              <div className="text-[var(--text-muted)]">CPU ABI</div>
              <div className="font-mono-code text-[var(--text-primary)] mt-0.5">
                {deviceHealth?.abi || '—'}
              </div>
            </div>
            <div>
              <div className="text-[var(--text-muted)]">{t(lang, 'Hardware', 'Phần cứng')}</div>
              <div className="font-mono-code text-[var(--text-primary)] mt-0.5">
                {deviceHealth?.hardware || '—'}
              </div>
            </div>
            <div>
              <div className="text-[var(--text-muted)]">{t(lang, 'Display', 'Màn hình')}</div>
              <div className="font-mono-code text-[var(--text-primary)] mt-0.5">
                {deviceHealth?.wmOverrideSize ?? deviceHealth?.wmPhysicalSize ?? '—'}
              </div>
            </div>
            <div>
              <div className="text-[var(--text-muted)]">DPI</div>
              <div className="font-mono-code text-[var(--text-primary)] mt-0.5 tabular-nums">
                {deviceHealth?.wmOverrideDensity != null
                  ? `${deviceHealth.wmOverrideDensity} (${t(lang, 'default', 'gốc')} ${deviceHealth.wmPhysicalDensity ?? '—'})`
                  : (deviceHealth?.wmPhysicalDensity ?? '—')}
              </div>
            </div>
          </div>
        </section>

        {/* Section 2: Popup Ad Culprit Finder */}
        <section
          aria-label={t(lang, 'Popup Ad Culprit Finder', 'Bắt ứng dụng gây quảng cáo')}
          className="rounded-[var(--radius-panel)] apple-card-specular border p-4 flex flex-col gap-3"
        >
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div>
              <div className="flex items-center gap-2">
                <Radar size={16} className="text-[var(--warning)]" />
                <h2 className="type-title-3 text-[var(--text-primary)]">
                  {t(lang, 'Popup Ad Culprit Finder', 'Bắt ứng dụng gây quảng cáo nổi')}
                </h2>
              </div>
              <p className="type-footnote text-[var(--text-muted)] mt-0.5">
                {t(
                  lang,
                  'Click the moment a pop-up ad appears on your phone to identify the exact foreground app and active overlay windows.',
                  'Bấm ngay lúc quảng cáo tự bật lên trên điện thoại để tóm chính xác ứng dụng đang chạy nổi và cửa sổ lớp phủ.',
                )}
              </p>
            </div>
            <AppleButton
              variant="primary"
              disabled={loadingCulprit}
              icon={
                loadingCulprit ? (
                  <Loader2 size={14} className="animate-spin" />
                ) : (
                  <Radar size={14} />
                )
              }
              onClick={() => void handleFindAdCulprit()}
            >
              {t(lang, 'Detect Active App & Overlays', 'Quét app đang hiện trên màn hình')}
            </AppleButton>
          </div>

          {foregroundReport && (
            <div className="rounded-[var(--radius-inner)] bg-[var(--bg-surface)] border border-[var(--border)] p-3 flex flex-col gap-2.5">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div className="min-w-0">
                  <div className="type-footnote text-[var(--text-muted)]">
                    {t(lang, 'Currently Foreground App', 'Ứng dụng đang chiếm màn hình')}
                  </div>
                  <div className="text-[13.5px] font-semibold text-[var(--text-primary)]">
                    {foregroundReport.focusedPackage
                      ? (rowMap.get(foregroundReport.focusedPackage) ?? foregroundReport.focusedPackage)
                      : t(lang, 'None detected', 'Không phát hiện')}
                  </div>
                  {foregroundReport.focusedPackage && (
                    <div className="font-mono-code text-[11.5px] text-[var(--text-muted)] break-all">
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
                      className="flex flex-wrap items-center justify-between gap-2 text-[12.5px]"
                    >
                      <div className="min-w-0">
                        <span className="font-semibold text-[var(--text-primary)]">
                          {rowMap.get(w.packageId) ?? w.packageId}
                        </span>{' '}
                        <span className="font-mono-code text-[11px] text-[var(--text-muted)]">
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
        </section>

        {/* Section 3: Safety-Gated System Tweaks */}
        <section
          aria-label={t(lang, 'System Tweaks', 'Tinh chỉnh hệ thống')}
          className="rounded-[var(--radius-panel)] apple-card-specular border p-4 flex flex-col gap-4"
        >
          <div className="flex items-center gap-2">
            <Zap size={16} className="text-[var(--accent)]" />
            <h2 className="type-title-3 text-[var(--text-primary)]">
              {t(lang, 'System Tweaks (Safety-Gated)', 'Tinh chỉnh hệ thống (Có kiểm duyệt an toàn)')}
            </h2>
          </div>

          {/* 3A: Private DNS Ad-Blocking */}
          <div className="flex flex-col gap-2">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="flex items-center gap-1.5 text-[13.5px] font-semibold text-[var(--text-primary)]">
                <Globe size={14} className="text-[var(--accent)]" />
                <span>{t(lang, 'Private DNS (System-Wide Ad Blocking)', 'Private DNS (Chặn quảng cáo toàn máy)')}</span>
              </div>
              <PillBadge label={activeDnsLabel} tone="neutral" />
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
            <div className="flex items-center gap-2 mt-0.5">
              <input
                type="text"
                value={customDns}
                onChange={(e) => setCustomDns(e.target.value)}
                placeholder={t(
                  lang,
                  'Custom DoT hostname (e.g. abc123.dns.nextdns.io)',
                  'Tên miền Private DNS tùy chỉnh (vd: abc123.dns.nextdns.io)',
                )}
                aria-label={t(lang, 'Custom Private DNS hostname', 'Tên miền Private DNS tùy chỉnh')}
                className="flex-1 h-[32px] px-3 rounded-[var(--radius-inner)] bg-[var(--input-bg)] border border-[var(--input-border)] text-[12.5px] font-mono-code text-[var(--text-primary)] placeholder:text-[var(--text-muted)] focus:outline-none focus:border-[var(--accent)]"
              />
              <AppleButton
                variant="secondary"
                size="compact"
                disabled={tweakBusy || !customDns.trim()}
                onClick={handleApplyCustomDns}
              >
                {t(lang, 'Set Host', 'Áp dụng')}
              </AppleButton>
            </div>
          </div>

          {/* 3B: Animation Speed Scales */}
          <div className="pt-3 border-t border-[var(--border)] flex flex-col gap-2">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="flex items-center gap-1.5 text-[13.5px] font-semibold text-[var(--text-primary)]">
                <Gauge size={14} className="text-[var(--accent)]" />
                <span>{t(lang, 'UI Animation Speed', 'Tốc độ hiệu ứng chuyển cảnh')}</span>
              </div>
              <PillBadge label={animScaleLabel} tone="neutral" />
            </div>
            <div className="flex flex-wrap items-center gap-1.5">
              {(
                [
                  [0, t(lang, '0× Instant', '0× Tức thì')],
                  [0.5, t(lang, '0.5× Snappy', '0.5× Nhanh mượt')],
                  [1, t(lang, '1× Default', '1× Mặc định')],
                  [1.5, t(lang, '1.5× Relaxed', '1.5× Chậm')],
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

          {/* 3C: Display DPI */}
          <div className="pt-3 border-t border-[var(--border)] flex flex-col gap-2">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="flex items-center gap-1.5 text-[13.5px] font-semibold text-[var(--text-primary)]">
                <Monitor size={14} className="text-[var(--accent)]" />
                <span>{t(lang, 'Display Scaling (DPI)', 'Mật độ hiển thị (DPI)')}</span>
              </div>
              <span className="type-footnote text-[var(--text-muted)]">
                {t(lang, 'Safe bounds: 160–640 DPI', 'Giới hạn an toàn: 160–640 DPI')}
              </span>
            </div>
            <div className="flex flex-wrap items-center gap-2">
              <input
                type="number"
                min={160}
                max={640}
                value={dpiInput}
                onChange={(e) => setDpiInput(e.target.value)}
                placeholder="480"
                aria-label={t(lang, 'Display DPI', 'Mật độ hiển thị DPI')}
                className="w-[120px] h-[32px] px-3 rounded-[var(--radius-inner)] bg-[var(--input-bg)] border border-[var(--input-border)] text-[13px] font-mono-code tabular-nums text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent)]"
              />
              <AppleButton
                variant="secondary"
                size="compact"
                disabled={tweakBusy || !dpiInput.trim()}
                onClick={handleApplyDpi}
              >
                {t(lang, 'Apply DPI', 'Đổi DPI')}
              </AppleButton>
              <AppleButton
                variant="secondary"
                size="compact"
                disabled={tweakBusy}
                icon={<RotateCcw size={13} className="text-[var(--text-muted)]" />}
                onClick={() => void requestTweak({ kind: 'resetDisplayOverrides' })}
              >
                {t(lang, 'Reset Display Defaults', 'Khôi phục màn hình gốc')}
              </AppleButton>
            </div>
          </div>
        </section>

        {/* Section 4: Live Running Processes & RAM Monitor */}
        <section
          aria-label={t(lang, 'Running Processes & RAM', 'Tiến trình đang chạy & RAM')}
          className="rounded-[var(--radius-panel)] apple-card-specular border p-4 flex flex-col gap-3"
        >
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div>
              <h2 className="type-title-3 text-[var(--text-primary)]">
                {t(lang, 'Running Processes & RAM Monitor', 'Tiến trình đang chạy & tiêu thụ RAM')}
              </h2>
              <p className="type-footnote text-[var(--text-muted)] mt-0.5">
                {t(
                  lang,
                  'Top memory consumers from dumpsys meminfo. Force stop or restrict background apps safely.',
                  'Danh sách ứng dụng chiếm RAM nhiều nhất theo dumpsys meminfo. Có thể buộc dừng hoặc chặn chạy ngầm.',
                )}
              </p>
            </div>
            <AppleButton
              variant="secondary"
              disabled={loadingProcs}
              icon={
                loadingProcs ? (
                  <Loader2 size={14} className="animate-spin text-[var(--accent)]" />
                ) : (
                  <Activity size={14} className="text-[var(--text-muted)]" />
                )
              }
              onClick={() => void handleLoadProcesses()}
            >
              {t(lang, 'Scan Running RAM', 'Quét tiến trình RAM')}
            </AppleButton>
          </div>

          {runningProcesses.length > 0 && (
            <div className="rounded-[var(--radius-inner)] bg-[var(--bg-surface)] border border-[var(--border)] divide-y divide-[var(--border)] max-h-[320px] overflow-y-auto">
              {runningProcesses.slice(0, 25).map((proc, idx) => (
                <div
                  key={`${proc.packageId}-${proc.pid ?? idx}`}
                  className="px-3 py-2 flex flex-wrap items-center justify-between gap-2 text-[12.5px]"
                >
                  <div className="min-w-0 flex-1">
                    <div className="flex items-center gap-2">
                      <span className="font-semibold text-[var(--text-primary)] truncate">
                        {rowMap.get(proc.packageId) ?? proc.packageId}
                      </span>
                      <PillBadge label={proc.category} tone="neutral" />
                    </div>
                    <div className="font-mono-code text-[11px] text-[var(--text-muted)] truncate">
                      {proc.packageId}
                      {proc.pid != null ? ` · PID ${proc.pid}` : ''}
                    </div>
                  </div>
                  <div className="flex items-center gap-2 shrink-0">
                    <span className="font-mono-code text-[12px] font-semibold text-[var(--text-primary)] tabular-nums min-w-[70px] text-right">
                      {(proc.pssKb / 1024).toFixed(1)} MB
                    </span>
                    <AppleButton
                      variant="secondary"
                      size="compact"
                      onClick={() => jumpToInspect(proc.packageId)}
                    >
                      {t(lang, 'Inspect', 'Xem')}
                    </AppleButton>
                    <AppleButton
                      variant="secondary"
                      size="compact"
                      icon={<Square size={11} className="text-[var(--text-muted)]" />}
                      title={t(lang, 'Force stop app', 'Buộc dừng')}
                      onClick={() => void desktopApi.forceStopPackage(proc.packageId)}
                    >
                      {t(lang, 'Stop', 'Dừng')}
                    </AppleButton>
                    <AppleButton
                      variant="secondary"
                      size="compact"
                      icon={<ShieldBan size={12} className="text-[var(--warning)]" />}
                      title={t(
                        lang,
                        'Restrict background execution (Safety Engine gated)',
                        'Chặn chạy ngầm (qua kiểm duyệt Safety Engine)',
                      )}
                      onClick={() => void handleRestrictSingle(proc.packageId)}
                    >
                      {t(lang, 'Restrict', 'Chặn ngầm')}
                    </AppleButton>
                  </div>
                </div>
              ))}
            </div>
          )}
        </section>

        {/* Section 5: Capture & Safe Power */}
        <section
          aria-label={t(lang, 'Capture & Power', 'Chụp màn hình & Nguồn')}
          className="rounded-[var(--radius-panel)] apple-card-specular border p-4 flex flex-col gap-3"
        >
          <div className="flex items-center gap-2">
            <Power size={16} className="text-[var(--danger)]" />
            <h2 className="type-title-3 text-[var(--text-primary)]">
              {t(lang, 'Screenshot & Safe Power Controls', 'Chụp màn hình & Nguồn an toàn')}
            </h2>
          </div>

          <div className="flex flex-wrap items-center justify-between gap-3">
            <AppleButton
              variant="secondary"
              disabled={screenshotBusy}
              icon={
                screenshotBusy ? (
                  <Loader2 size={14} className="animate-spin text-[var(--accent)]" />
                ) : (
                  <Camera size={14} className="text-[var(--text-muted)]" />
                )
              }
              onClick={() => void handleScreenshot()}
            >
              {t(lang, 'Save Phone Screenshot...', 'Chụp màn hình điện thoại...')}
            </AppleButton>

            <div className="flex flex-wrap items-center gap-2">
              {(
                [
                  ['normal', t(lang, 'Reboot', 'Khởi động lại')],
                  ['recovery', 'Recovery'],
                  ['bootloader', 'Bootloader'],
                ] as Array<[RebootTarget, string]>
              ).map(([target, lbl]) => (
                <AppleButton
                  key={target}
                  variant={target === 'normal' ? 'secondary' : 'danger'}
                  size="compact"
                  disabled={tweakBusy}
                  icon={<Power size={13} />}
                  onClick={() => void requestTweak({ kind: 'safeReboot', target })}
                >
                  {lbl}
                </AppleButton>
              ))}
            </div>
          </div>
        </section>
      </div>
    </div>
  );
}
