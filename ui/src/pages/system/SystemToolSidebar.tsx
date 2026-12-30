import { Activity, Cpu, Globe, Radar, Sparkles } from 'lucide-react';
import { t } from '../../lib/i18n';
import { useAppStore, type SystemToolId } from '../../store/useAppStore';
import { pct } from './helpers';

export function SystemToolSidebar() {
  const lang = useAppStore((s) => s.lang);
  const activeDevice = useAppStore((s) => s.activeDevice);
  const deviceHealth = useAppStore((s) => s.deviceHealth);
  const isAcPowered =
    activeDevice?.capabilities?.hasBattery === false && deviceHealth?.batteryLevel == null;
  const deviceAudit = useAppStore((s) => s.deviceAudit);
  const auditBaselineMemKb = useAppStore((s) => s.auditBaselineMemKb);
  const auditBaselineServices = useAppStore((s) => s.auditBaselineServices);
  const runningProcessesCount = useAppStore((s) => s.runningProcesses.length);
  const adTrapRunning = useAppStore((s) => s.adTrapRunning);
  const adTrapRemainingSecs = useAppStore((s) => s.adTrapRemainingSecs);
  const adTrapHitsCount = useAppStore((s) => s.adTrapHits.length);
  const systemTool = useAppStore((s) => s.systemTool);
  const setSystemTool = useAppStore((s) => s.setSystemTool);

  const memUsedKb =
    deviceHealth?.memTotalKb != null && deviceHealth?.memAvailableKb != null
      ? Math.max(0, deviceHealth.memTotalKb - deviceHealth.memAvailableKb)
      : null;
  const memPct = pct(memUsedKb, deviceHealth?.memTotalKb ?? null);

  const memDeltaKbGlobal =
    auditBaselineMemKb !== null && deviceAudit?.memAvailableKb != null
      ? deviceAudit.memAvailableKb - auditBaselineMemKb
      : null;
  const svcDeltaGlobal =
    auditBaselineServices !== null && deviceAudit != null
      ? deviceAudit.activeServicesCount - auditBaselineServices
      : null;

  const toolItems: Array<{
    id: SystemToolId;
    label: string;
    icon: typeof Sparkles;
    badge?: string;
  }> = [
    {
      id: 'lag',
      label: t(lang, 'Speed & Cleanup', 'Chẩn đoán máy lag'),
      icon: Sparkles,
      badge: deviceAudit
        ? String(deviceAudit.bloatRamHogs.length + deviceAudit.backgroundDrainers.length)
        : undefined,
    },
    {
      id: 'adtrap',
      label: t(lang, 'Pop-up Ad Finder', 'Bẫy quảng cáo 30s'),
      icon: Radar,
      badge: adTrapRunning
        ? `${adTrapRemainingSecs}s`
        : adTrapHitsCount > 0
          ? String(adTrapHitsCount)
          : undefined,
    },
    {
      id: 'vitals',
      label: t(lang, 'Device Health', 'Sức khỏe thiết bị'),
      icon: Cpu,
      badge: isAcPowered
        ? 'AC'
        : deviceHealth?.batteryLevel != null
          ? `${deviceHealth.batteryLevel}%`
          : undefined,
    },
    {
      id: 'dns',
      label: t(lang, 'Private DNS & Speed', 'Private DNS & Tốc độ'),
      icon: Globe,
      badge: deviceHealth?.privateDnsMode === 'hostname' ? t(lang, 'On', 'Bật') : undefined,
    },
    {
      id: 'processes',
      label: t(lang, 'Top RAM Apps', 'Tiến trình RAM cao'),
      icon: Activity,
      badge: runningProcessesCount > 0 ? String(runningProcessesCount) : undefined,
    },
  ];

  return (
      <aside
        aria-label={t(lang, 'System diagnostic tools', 'Công cụ chẩn đoán hệ thống')}
        className="w-[216px] shrink-0 h-full bg-[var(--bg-surface)] border-r border-[var(--border)] p-2.5 flex flex-col justify-between gap-3 select-none overflow-y-auto"
      >
        <div className="flex flex-col gap-0.5">
          <div className="px-2 pb-1.5 text-[10.5px] font-semibold uppercase tracking-[0.05em] text-[var(--text-muted)]">
            {t(lang, 'Diagnostic Tools', 'Công cụ chẩn đoán')}
          </div>
          {toolItems.map((item) => {
            const Icon = item.icon;
            const active = systemTool === item.id;
            return (
              <button
                key={item.id}
                type="button"
                aria-current={active ? 'page' : undefined}
                onClick={() => setSystemTool(item.id)}
                className={`h-[34px] px-3 rounded-full flex items-center justify-between gap-2 text-[12.5px] cursor-pointer transition-colors duration-100 ${
                  active
                    ? 'bg-[var(--accent-soft)] text-[var(--accent-text)] font-medium'
                    : 'text-[var(--text-secondary)] hover:bg-[var(--bg-control)] hover:text-[var(--text-primary)]'
                }`}
              >
                <span className="flex items-center gap-2 min-w-0">
                  <Icon size={14} className="shrink-0" />
                  <span className="truncate">{item.label}</span>
                </span>
                {item.badge && (
                  <span className="font-mono-code text-[11px] opacity-80 tabular-nums shrink-0">
                    {item.badge}
                  </span>
                )}
              </button>
            );
          })}
        </div>

        {/* Pinned Live Vitals & Impact Summary */}
        <div className="rounded-[var(--radius-card)] bg-[var(--bg-canvas)] border border-[var(--border)] p-3 flex flex-col gap-1.5 text-[11.5px]">
          <div className="text-[10.5px] font-semibold uppercase tracking-[0.05em] text-[var(--text-muted)]">
            {memDeltaKbGlobal != null && Math.abs(memDeltaKbGlobal) >= 1024
              ? t(lang, 'Before → After Impact', 'Hiệu quả sau dọn')
              : t(lang, 'Live Device Vitals', 'Thông số hiện tại')}
          </div>
          <div className="flex items-center justify-between">
            <span className="text-[var(--text-secondary)]">
              {isAcPowered ? t(lang, 'Power', 'Nguồn') : t(lang, 'Battery', 'Pin')}
            </span>
            <span className="font-mono-code font-semibold text-[var(--text-primary)] tabular-nums">
              {isAcPowered
                ? t(lang, 'AC', 'Trực tiếp')
                : deviceHealth?.batteryLevel != null
                  ? `${deviceHealth.batteryLevel}%`
                  : '—'}
            </span>
          </div>
          <div className="flex items-center justify-between">
            <span className="text-[var(--text-secondary)]">RAM</span>
            <span className="font-mono-code font-semibold text-[var(--text-primary)] tabular-nums">
              {memUsedKb != null ? `${memPct}%` : '—'}
            </span>
          </div>
          {memDeltaKbGlobal != null && Math.abs(memDeltaKbGlobal) >= 1024 && (
            <div className="pt-1 mt-0.5 border-t border-[var(--hairline)] flex items-center justify-between text-[var(--success)] font-medium">
              <span>{t(lang, 'RAM delta', 'RAM trống')}</span>
              <span className="font-mono-code tabular-nums">
                {memDeltaKbGlobal > 0 ? '+' : ''}
                {(memDeltaKbGlobal / 1024).toFixed(0)} MB
              </span>
            </div>
          )}
          {svcDeltaGlobal != null && svcDeltaGlobal !== 0 && (
            <div className="flex items-center justify-between text-[var(--success)] font-medium">
              <span>{t(lang, 'Tasks', 'Tác vụ nền')}</span>
              <span className="font-mono-code tabular-nums">
                {auditBaselineServices} → {deviceAudit?.activeServicesCount}
              </span>
            </div>
          )}
        </div>
      </aside>
  );
}
