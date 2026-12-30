import { BatteryCharging, Cpu, HardDrive, Plug, Smartphone, Tablet, Tv } from 'lucide-react';
import {
  formatBatteryHealth,
  formatBatteryStatus,
  formatFormFactor,
  isTvFormFactor,
  t,
} from '../../lib/i18n';
import { useAppStore } from '../../store/useAppStore';
import { AppleCard } from '../../components/AppleControls';
import { formatKb, pct } from './helpers';

export function DeviceVitalsPanel() {
  const lang = useAppStore((s) => s.lang);
  const activeDevice = useAppStore((s) => s.activeDevice);
  const deviceHealth = useAppStore((s) => s.deviceHealth);
  const isAcPowered =
    activeDevice?.capabilities?.hasBattery === false && deviceHealth?.batteryLevel == null;
  const formFactor = activeDevice?.formFactor ?? 'unknown';
  const isTv = Boolean(activeDevice?.isTvEnvironment) || isTvFormFactor(formFactor);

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

  return (
        <div
          aria-label={t(lang, 'Device Health', 'Sức khỏe thiết bị')}
          className="flex-1 min-h-0 overflow-y-auto pb-2"
        >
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
                          formatBatteryStatus(deviceHealth?.batteryStatus, lang),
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
  );
}
