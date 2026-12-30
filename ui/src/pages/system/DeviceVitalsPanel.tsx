import { useState } from 'react';
import {
  BatteryCharging,
  Cpu,
  HardDrive,
  Plug,
  ShieldCheck,
  Smartphone,
  Tablet,
  Tv,
} from 'lucide-react';
import { desktopApi } from '../../api/tauri';
import {
  formatBatteryHealth,
  formatBatteryStatus,
  formatFormFactor,
  isTvFormFactor,
  t,
} from '../../lib/i18n';
import { useAppStore } from '../../store/useAppStore';
import type { HealthCheckStatus, PostDebloatHealthReportDto } from '../../types/ipc';
import { AppleButton, AppleCard, PillBadge } from '../../components/AppleControls';
import {
  formatCryptoState,
  formatDisplaySummary,
  formatFirstUseDate,
  formatKb,
  formatPlugType,
  formatPowerWatts,
  formatShortKernel,
  formatSocDisplay,
  formatUptime,
  formatVerifiedBoot,
  pct,
} from './helpers';

function toneClass(tone: 'success' | 'warning' | 'danger' | 'neutral') {
  switch (tone) {
    case 'success':
      return 'text-[var(--success)] font-medium';
    case 'warning':
      return 'text-[var(--warning)] font-medium';
    case 'danger':
      return 'text-[var(--danger)] font-medium';
    default:
      return 'text-[var(--text-primary)]';
  }
}

export function DeviceVitalsPanel() {
  const lang = useAppStore((s) => s.lang);
  const activeDevice = useAppStore((s) => s.activeDevice);
  const deviceHealth = useAppStore((s) => s.deviceHealth);
  const isAcPowered =
    activeDevice?.capabilities?.hasBattery === false && deviceHealth?.batteryLevel == null;
  const formFactor = activeDevice?.formFactor ?? 'unknown';
  const isTv = Boolean(activeDevice?.isTvEnvironment) || isTvFormFactor(formFactor);
  const pushToast = useAppStore((s) => s.pushToast);
  const [healthCheckBusy, setHealthCheckBusy] = useState(false);
  const [healthReport, setHealthReport] = useState<PostDebloatHealthReportDto | null>(null);
  const [lastCheckedAt, setLastCheckedAt] = useState<string | null>(null);

  const runHealthCheck = async () => {
    if (!activeDevice || healthCheckBusy) return;
    setHealthCheckBusy(true);
    try {
      const rep = await desktopApi.runPostDebloatHealthCheck();
      setHealthReport(rep);
      setLastCheckedAt(
        new Date().toLocaleTimeString([], { hour: '2-digit', minute: '2-digit', second: '2-digit' }),
      );
    } catch (e) {
      pushToast({ level: 'error', en: String(e), vi: String(e) });
    } finally {
      setHealthCheckBusy(false);
    }
  };

  const healthTone = (status: HealthCheckStatus) => {
    switch (status) {
      case 'healthy':
        return 'success' as const;
      case 'warning':
        return 'warning' as const;
      case 'critical':
        return 'danger' as const;
      default:
        return 'neutral' as const;
    }
  };

  const healthLabel = (status: HealthCheckStatus) => {
    switch (status) {
      case 'healthy':
        return t(lang, 'Healthy', 'Ổn định');
      case 'warning':
        return t(lang, 'Warning', 'Cảnh báo');
      case 'critical':
        return t(lang, 'Critical', 'Nghiêm trọng');
      case 'unsupported':
        return t(lang, 'Unsupported', 'Không áp dụng');
      default:
        return t(lang, 'Unknown', 'Chưa rõ');
    }
  };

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

  const plugLabel = formatPlugType(deviceHealth?.batteryPlugType, lang);
  const batteryStatusText = formatBatteryStatus(deviceHealth?.batteryStatus, lang);
  const batteryStatusWithPlug =
    batteryStatusText && plugLabel && deviceHealth?.batteryStatus === 'Charging'
      ? `${batteryStatusText} (${plugLabel})`
      : batteryStatusText;

  const socDisplay = formatSocDisplay(
    deviceHealth?.socManufacturer,
    deviceHealth?.socModel,
    deviceHealth?.hardware,
    deviceHealth?.cpuCores,
    lang,
  );
  const displaySummary = formatDisplaySummary(
    deviceHealth?.wmOverrideSize ?? deviceHealth?.wmPhysicalSize,
    deviceHealth?.wmOverrideDensity ?? deviceHealth?.wmPhysicalDensity,
    deviceHealth?.displayRefreshHz,
    deviceHealth?.displayMaxRefreshHz,
  );

  const powerWatts = formatPowerWatts(
    deviceHealth?.batteryVoltageMv,
    deviceHealth?.batteryCurrentMa,
  );
  const chargeMah =
    deviceHealth?.batteryChargeCounterUah != null && deviceHealth.batteryChargeCounterUah > 0
      ? Math.round(deviceHealth.batteryChargeCounterUah / 1000)
      : null;

  const hasBatteryDetails =
    !isAcPowered &&
    (deviceHealth?.batteryCapacityPct != null ||
      deviceHealth?.batteryCycleCount != null ||
      Boolean(deviceHealth?.batteryFirstUseDate) ||
      chargeMah != null ||
      deviceHealth?.batteryCurrentMa != null ||
      Boolean(deviceHealth?.batteryTechnology));

  const asocTone: 'success' | 'warning' | 'danger' | 'neutral' =
    deviceHealth?.batteryCapacityPct == null
      ? 'neutral'
      : deviceHealth.batteryCapacityPct >= 80
        ? 'success'
        : deviceHealth.batteryCapacityPct >= 65
          ? 'warning'
          : 'danger';

  const vboot = formatVerifiedBoot(deviceHealth?.verifiedBootState, lang);
  const crypto = formatCryptoState(deviceHealth?.cryptoState, lang);

  const hasSystemSecurityDetails = Boolean(
    deviceHealth?.oemUiVersion ||
      deviceHealth?.buildId ||
      deviceHealth?.deviceCodename ||
      deviceHealth?.kernelVersion ||
      deviceHealth?.uptimeSecs != null ||
      deviceHealth?.verifiedBootState ||
      deviceHealth?.cryptoState ||
      deviceHealth?.trebleEnabled != null ||
      deviceHealth?.abUpdate != null ||
      deviceHealth?.wifiIp ||
      deviceHealth?.timezone,
  );

  return (
    <div
      aria-label={t(lang, 'Device Health', 'Sức khỏe thiết bị')}
      className="flex-1 min-h-0 overflow-y-auto pb-4 flex flex-col gap-4"
    >
      {/* Post-Debloat Health Check (top of Device Health for immediate visibility) */}
      <div>
        <div className="flex items-center justify-between gap-2 px-1 mb-1.5">
          <h2 className="type-section-label">
            {t(lang, 'Post-Debloat Health Check', 'Kiểm tra ổn định sau dọn dẹp')}
          </h2>
          {lastCheckedAt && (
            <span className="text-[11.5px] font-mono-code text-[var(--text-muted)] tabular-nums">
              {t(lang, `Checked ${lastCheckedAt}`, `Kiểm tra lúc ${lastCheckedAt}`)}
            </span>
          )}
        </div>
        <AppleCard padded={false} className="divide-y divide-[var(--border)]">
          <div className="px-4 py-3 flex flex-wrap items-center justify-between gap-2.5">
            <div className="min-w-0 flex-1">
              <div className="type-body font-medium text-[var(--text-primary)]">
                {t(
                  lang,
                  'Verify Home Screen, Keyboard, Web Viewer & App Installer',
                  'Kiểm tra Màn hình chính, Bàn phím, Trình hiển thị web (WebView) & Cài đặt ứng dụng',
                )}
              </div>
              <p className="type-footnote text-[var(--text-muted)] mt-0.5">
                {t(
                  lang,
                  'Checks both app state and real readiness; items that cannot be tested from a computer are clearly marked Unknown / Not applicable.',
                  'Tách bạch trạng thái bật/tắt với khả năng hoạt động thực tế; mục chưa thể kiểm tra tự động từ máy tính sẽ ghi rõ Chưa rõ / Không áp dụng.',
                )}
              </p>
            </div>
            <AppleButton
              variant="primary"
              className="min-w-[144px]"
              disabled={!activeDevice}
              loading={healthCheckBusy}
              icon={<ShieldCheck size={14} />}
              onClick={() => void runHealthCheck()}
            >
              {healthCheckBusy
                ? t(lang, 'Checking', 'Đang kiểm tra')
                : t(lang, 'Run Health Check', 'Kiểm tra ngay')}
            </AppleButton>
          </div>
          {healthReport && (
            <div className="divide-y divide-[var(--border)]">
              {healthReport.items.map((it) => (
                <div key={it.id} className="px-4 py-2.5 flex flex-col gap-1 text-[12.5px]">
                  <div className="flex items-center justify-between gap-2">
                    <span className="font-semibold text-[var(--text-primary)]">
                      {lang === 'vi' ? it.titleVi : it.titleEn}
                    </span>
                    <PillBadge label={healthLabel(it.status)} tone={healthTone(it.status)} />
                  </div>
                  <div className="text-[var(--text-muted)]">
                    <strong className="font-medium text-[var(--text-primary)]">
                      {t(lang, 'Package', 'Gói')}:
                    </strong>{' '}
                    {lang === 'vi' ? it.packageStateVi : it.packageStateEn}
                  </div>
                  <div className="text-[var(--text-muted)]">
                    <strong className="font-medium text-[var(--text-primary)]">
                      {t(lang, 'Capability', 'Thực tế')}:
                    </strong>{' '}
                    {lang === 'vi' ? it.runtimeCapabilityVi : it.runtimeCapabilityEn}
                  </div>
                </div>
              ))}
            </div>
          )}
        </AppleCard>
      </div>

      {/* Card 1: Core Vitals (Battery, RAM, Storage + Hardware Strip) */}
      <div>
        <h2 className="type-section-label px-1 mb-1.5">
          {t(lang, 'Device Health', 'Sức khỏe thiết bị')}
        </h2>
        <AppleCard padded={false} className="divide-y divide-[var(--hairline)]">
          <div className="grid grid-cols-1 md:grid-cols-3 divide-y md:divide-y-0 md:divide-x divide-[var(--hairline)]">
            {/* Battery or AC Power (capability-aware for TV / TV Box) */}
            <div className="px-4 py-3.5 flex flex-col gap-1.5">
              {isAcPowered ? (
                <>
                  <div className="flex items-center justify-between">
                    <span className="type-footnote font-medium text-[var(--text-muted)] flex items-center gap-1.5">
                      <Plug size={14} className="text-[var(--success)]" />
                      {t(lang, 'Power', 'Nguồn điện')}
                    </span>
                    <span className="font-mono-code text-[15px] font-semibold text-[var(--text-primary)]">
                      {t(lang, 'AC Power', 'Trực tiếp')}
                    </span>
                  </div>
                  <div className="h-[3px] w-full rounded-full bg-[var(--success)]/35 overflow-hidden" />
                  <div className="type-footnote text-[var(--text-muted)]">
                    {t(
                      lang,
                      'Mains powered (no internal battery)',
                      'Thiết bị dùng nguồn cắm trực tiếp (không có pin)',
                    )}
                  </div>
                </>
              ) : (
                <>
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
                      style={{
                        width: `${Math.max(0, Math.min(100, deviceHealth?.batteryLevel ?? 0))}%`,
                      }}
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
                        batteryStatusWithPlug,
                        formatBatteryHealth(deviceHealth?.batteryHealth, lang),
                      ]
                        .filter(Boolean)
                        .join(' · ') || '—'}
                    </span>
                  </div>
                </>
              )}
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

          <div className="px-4 py-2.5 grid grid-cols-2 md:grid-cols-4 gap-3 text-[13px]">
            <div>
              <div className="text-[var(--text-muted)]">
                {t(lang, 'Device Type', 'Loại thiết bị')}
              </div>
              <div className="text-[var(--text-primary)] font-medium mt-0.5 flex items-center gap-1.5">
                {isTv ? (
                  <Tv size={13.5} className="text-[var(--text-muted)] shrink-0" />
                ) : formFactor === 'tablet' ? (
                  <Tablet size={13.5} className="text-[var(--text-muted)] shrink-0" />
                ) : (
                  <Smartphone size={13.5} className="text-[var(--text-muted)] shrink-0" />
                )}
                <span className="truncate">{formatFormFactor(formFactor, lang)}</span>
              </div>
            </div>
            <div>
              <div className="text-[var(--text-muted)]">
                {t(lang, 'Chip Architecture', 'Kiến trúc chip')}
              </div>
              <div className="font-mono-code text-[var(--text-primary)] mt-0.5">
                {deviceHealth?.abi || '-'}
              </div>
            </div>
            <div className="min-w-0">
              <div className="text-[var(--text-muted)]">
                {t(lang, 'Processor', 'Chip xử lý')}
              </div>
              <div
                title={socDisplay}
                className="font-mono-code text-[var(--text-primary)] mt-0.5 truncate"
              >
                {socDisplay}
              </div>
            </div>
            <div className="min-w-0">
              <div className="text-[var(--text-muted)]">{t(lang, 'Display', 'Màn hình')}</div>
              <div
                title={displaySummary}
                className="font-mono-code text-[var(--text-primary)] mt-0.5 truncate"
              >
                {displaySummary}
              </div>
            </div>
          </div>
        </AppleCard>
      </div>

      {/* Card 2: Detailed Battery Diagnostics (shown when extended battery telemetry is present) */}
      {hasBatteryDetails && (
        <div>
          <h2 className="type-section-label px-1 mb-1.5">
            {t(lang, 'Battery Diagnostics', 'Chi tiết pin')}
          </h2>
          <AppleCard padded={false}>
            <div className="px-4 py-3 grid grid-cols-2 md:grid-cols-4 gap-x-4 gap-y-3 text-[13px]">
              {deviceHealth?.batteryCapacityPct != null && (
                <div>
                  <div className="text-[var(--text-muted)]">
                    {t(lang, 'Battery Health (ASOC)', 'Độ bền pin (ASOC)')}
                  </div>
                  <div
                    className={`font-mono-code text-[14px] mt-0.5 tabular-nums ${toneClass(asocTone)}`}
                  >
                    {deviceHealth.batteryCapacityPct}%
                  </div>
                </div>
              )}
              {deviceHealth?.batteryCycleCount != null && (
                <div>
                  <div className="text-[var(--text-muted)]">
                    {t(lang, 'Charge Cycles', 'Chu kỳ sạc')}
                  </div>
                  <div className="font-mono-code text-[var(--text-primary)] font-medium mt-0.5 tabular-nums">
                    {deviceHealth.batteryCycleCount.toLocaleString()}{' '}
                    {t(lang, 'cycles', 'lần')}
                  </div>
                </div>
              )}
              {deviceHealth?.batteryFirstUseDate && (
                <div>
                  <div className="text-[var(--text-muted)]">
                    {t(lang, 'First Use Date', 'Ngày kích hoạt pin')}
                  </div>
                  <div className="font-mono-code text-[var(--text-primary)] mt-0.5 tabular-nums">
                    {formatFirstUseDate(deviceHealth.batteryFirstUseDate, lang)}
                  </div>
                </div>
              )}
              {(deviceHealth?.batteryCurrentMa != null || powerWatts) && (
                <div>
                  <div className="text-[var(--text-muted)]">
                    {t(lang, 'Live Current / Power', 'Dòng & công suất')}
                  </div>
                  <div className="font-mono-code text-[var(--text-primary)] mt-0.5 tabular-nums">
                    {deviceHealth?.batteryCurrentMa != null
                      ? `${deviceHealth.batteryCurrentMa} mA`
                      : ''}
                    {powerWatts ? ` (~${powerWatts})` : ''}
                  </div>
                </div>
              )}
              {chargeMah != null && (
                <div>
                  <div className="text-[var(--text-muted)]">
                    {t(lang, 'Current Charge', 'Dung lượng hiện tại')}
                  </div>
                  <div className="font-mono-code text-[var(--text-primary)] mt-0.5 tabular-nums">
                    {chargeMah.toLocaleString()} mAh
                  </div>
                </div>
              )}
              {(plugLabel || deviceHealth?.batteryTechnology) && (
                <div>
                  <div className="text-[var(--text-muted)]">
                    {t(lang, 'Power & Tech', 'Nguồn & công nghệ')}
                  </div>
                  <div className="font-mono-code text-[var(--text-primary)] mt-0.5">
                    {[plugLabel, deviceHealth?.batteryTechnology].filter(Boolean).join(' · ')}
                  </div>
                </div>
              )}
            </div>
          </AppleCard>
        </div>
      )}

      {/* Card 3: System Software & Security / Network */}
      {hasSystemSecurityDetails && (
        <div>
          <h2 className="type-section-label px-1 mb-1.5">
            {t(lang, 'System & Security', 'Hệ thống & Bảo mật')}
          </h2>
          <AppleCard padded={false}>
            <div className="grid grid-cols-1 md:grid-cols-2 divide-y md:divide-y-0 md:divide-x divide-[var(--hairline)]">
              {/* Software & Kernel */}
              <div className="px-4 py-3">
                <div className="type-footnote font-semibold text-[var(--text-secondary)] mb-2 flex items-center gap-1.5">
                  <Smartphone size={13.5} className="text-[var(--text-muted)]" />
                  {t(lang, 'Software & OS', 'Phần mềm & Hệ điều hành')}
                </div>
                <div className="inspector-kv-list">
                  {deviceHealth?.oemUiVersion && (
                    <div className="inspector-kv-row">
                      <span className="text-[var(--text-muted)] shrink-0">
                        {t(lang, 'OEM Interface', 'Giao diện hãng')}
                      </span>
                      <span className="text-[var(--text-primary)] font-medium text-right truncate">
                        {deviceHealth.oemUiVersion}
                      </span>
                    </div>
                  )}
                  {deviceHealth?.deviceCodename && (
                    <div className="inspector-kv-row">
                      <span className="text-[var(--text-muted)] shrink-0">
                        {t(lang, 'Codename', 'Mã thiết bị')}
                      </span>
                      <span className="font-mono-code text-[var(--text-primary)] text-right truncate">
                        {deviceHealth.deviceCodename}
                      </span>
                    </div>
                  )}
                  {deviceHealth?.buildId && (
                    <div className="inspector-kv-row">
                      <span className="text-[var(--text-muted)] shrink-0">
                        {t(lang, 'Build ID', 'Mã bản dựng')}
                      </span>
                      <span
                        title={deviceHealth.buildId}
                        className="font-mono-code text-[var(--text-primary)] text-right truncate max-w-[240px]"
                      >
                        {deviceHealth.buildId}
                      </span>
                    </div>
                  )}
                  {deviceHealth?.kernelVersion && (
                    <div className="inspector-kv-row">
                      <span className="text-[var(--text-muted)] shrink-0">Kernel</span>
                      <span
                        title={deviceHealth.kernelVersion}
                        className="font-mono-code text-[var(--text-primary)] text-right truncate max-w-[240px]"
                      >
                        {formatShortKernel(deviceHealth.kernelVersion)}
                      </span>
                    </div>
                  )}
                  {deviceHealth?.uptimeSecs != null && (
                    <div className="inspector-kv-row">
                      <span className="text-[var(--text-muted)] shrink-0">
                        {t(lang, 'Uptime', 'Thời gian bật máy')}
                      </span>
                      <span className="text-[var(--text-primary)] text-right tabular-nums">
                        {formatUptime(deviceHealth.uptimeSecs, lang)}
                      </span>
                    </div>
                  )}
                </div>
              </div>

              {/* Security & Network */}
              <div className="px-4 py-3">
                <div className="type-footnote font-semibold text-[var(--text-secondary)] mb-2 flex items-center gap-1.5">
                  <ShieldCheck size={13.5} className="text-[var(--text-muted)]" />
                  {t(lang, 'Security & Network', 'Bảo mật & Kết nối')}
                </div>
                <div className="inspector-kv-list">
                  {deviceHealth?.verifiedBootState && (
                    <div className="inspector-kv-row">
                      <span className="text-[var(--text-muted)] shrink-0">Verified Boot</span>
                      <span className={`text-right truncate ${toneClass(vboot.tone)}`}>
                        {vboot.label}
                      </span>
                    </div>
                  )}
                  {deviceHealth?.cryptoState && (
                    <div className="inspector-kv-row">
                      <span className="text-[var(--text-muted)] shrink-0">
                        {t(lang, 'Storage Encryption', 'Mã hóa bộ nhớ')}
                      </span>
                      <span className={`text-right truncate ${toneClass(crypto.tone)}`}>
                        {crypto.label}
                      </span>
                    </div>
                  )}
                  {(deviceHealth?.trebleEnabled != null || deviceHealth?.abUpdate != null) && (
                    <div className="inspector-kv-row">
                      <span className="text-[var(--text-muted)] shrink-0">
                        {t(lang, 'Treble / A/B Slots', 'Project Treble / Phân vùng A/B')}
                      </span>
                      <span className="text-[var(--text-primary)] text-right">
                        {[
                          deviceHealth?.trebleEnabled != null
                            ? deviceHealth.trebleEnabled
                              ? t(lang, 'Treble', 'Treble: Có')
                              : t(lang, 'No Treble', 'Treble: Không')
                            : null,
                          deviceHealth?.abUpdate != null
                            ? deviceHealth.abUpdate
                              ? t(lang, 'A/B', 'A/B: Có')
                              : t(lang, 'A-only', 'A/B: Không')
                            : null,
                        ]
                          .filter(Boolean)
                          .join(' · ')}
                      </span>
                    </div>
                  )}
                  {deviceHealth?.wifiIp && (
                    <div className="inspector-kv-row">
                      <span className="text-[var(--text-muted)] shrink-0">
                        {t(lang, 'Wi-Fi IP', 'Địa chỉ IP Wi-Fi')}
                      </span>
                      <span className="font-mono-code text-[var(--text-primary)] text-right tabular-nums">
                        {deviceHealth.wifiIp}
                      </span>
                    </div>
                  )}
                  {deviceHealth?.timezone && (
                    <div className="inspector-kv-row">
                      <span className="text-[var(--text-muted)] shrink-0">
                        {t(lang, 'Timezone', 'Múi giờ')}
                      </span>
                      <span className="font-mono-code text-[var(--text-primary)] text-right truncate">
                        {deviceHealth.timezone}
                      </span>
                    </div>
                  )}
                </div>
              </div>
            </div>
          </AppleCard>
        </div>
      )}
    </div>
  );
}
