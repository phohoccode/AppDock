import { useEffect, useMemo, useRef, useState, type Dispatch, type SetStateAction } from 'react';
import {
  CheckCircle2,
  RefreshCw,
  ShieldAlert,
  ShieldBan,
  Sparkles,
  Stethoscope,
  Trash2,
  X,
} from 'lucide-react';
import { desktopApi } from '../../api/tauri';
import { t } from '../../lib/i18n';
import { useAppStore } from '../../store/useAppStore';
import type {
  ActionItemInput,
  MultiProfileAuditReportDto,
  OemAssistantReportDto,
} from '../../types/ipc';
import { AppIcon } from '../../components/AppIcon';
import { AppleButton, AppleCard, AppleCheckbox, PillBadge } from '../../components/AppleControls';
import { formatKb } from './helpers';

export function LagAuditPanel({
  selectedHogs,
  setSelectedHogs,
  restrictingPkg,
  onRestrictSingle,
  onRequestDryRun,
  onJumpToInspect,
}: {
  selectedHogs: Record<string, true>;
  setSelectedHogs: Dispatch<SetStateAction<Record<string, true>>>;
  restrictingPkg: string | null;
  onRestrictSingle: (packageId: string) => Promise<void>;
  onRequestDryRun: (items: ActionItemInput[]) => void;
  onJumpToInspect: (packageId: string) => void;
}) {
  const lang = useAppStore((s) => s.lang);
  const activeDevice = useAppStore((s) => s.activeDevice);
  const rows = useAppStore((s) => s.rows);
  const rowsCount = rows.length;
  const iconStates = useAppStore((s) => s.iconStates);
  const users = useAppStore((s) => s.users);
  const safetyMode = useAppStore((s) => s.safetyMode);
  const deviceAudit = useAppStore((s) => s.deviceAudit);
  const setDeviceAudit = useAppStore((s) => s.setDeviceAudit);
  const setRunningProcesses = useAppStore((s) => s.setRunningProcesses);
  const auditBaselineMemKb = useAppStore((s) => s.auditBaselineMemKb);
  const auditBaselineServices = useAppStore((s) => s.auditBaselineServices);
  const setAuditBaseline = useAppStore((s) => s.setAuditBaseline);
  const restrictedPkgs = useAppStore((s) => s.restrictedPackages);
  const recordRestrictBackgroundResult = useAppStore((s) => s.recordRestrictBackgroundResult);
  const setActiveTab = useAppStore((s) => s.setActiveTab);
  const pushToast = useAppStore((s) => s.pushToast);

  const handleRestrictSingle = onRestrictSingle;

  const [loadingAudit, setLoadingAudit] = useState(false);
  const [restrictingAllBg, setRestrictingAllBg] = useState(false);
  const [oemReport, setOemReport] = useState<OemAssistantReportDto | null>(null);
  const [multiProfileBusy, setMultiProfileBusy] = useState(false);
  const [multiProfileReport, setMultiProfileReport] =
    useState<MultiProfileAuditReportDto | null>(null);
  const requestedIconsRef = useRef<Set<string>>(new Set());

  const rowByPkg = useMemo(() => {
    const m = new Map<string, (typeof rows)[number]>();
    for (const r of rows) m.set(r.packageId, r);
    return m;
  }, [rows]);

  useEffect(() => {
    if (!deviceAudit) return;
    const currentIcons = useAppStore.getState().iconStates;
    const pkgs = [
      ...deviceAudit.bloatRamHogs.map((i) => i.packageId),
      ...deviceAudit.adwareSuspects.map((i) => i.packageId),
      ...deviceAudit.backgroundDrainers.map((i) => i.packageId),
    ];
    for (const pid of pkgs) {
      const matched = rowByPkg.get(pid);
      if (!matched?.baseApkPath) continue;
      if (currentIcons[pid] || requestedIconsRef.current.has(pid)) continue;
      requestedIconsRef.current.add(pid);
      void desktopApi.requestPackageIcon(pid, matched.baseApkPath, false);
    }
  }, [deviceAudit, rowByPkg]);

  useEffect(() => {
    setMultiProfileReport(null);
    if (!activeDevice) {
      setOemReport(null);
      return;
    }
    void desktopApi
      .getOemAssistantReport()
      .then((rep) => setOemReport(rep))
      .catch(() => undefined);
  }, [activeDevice, rowsCount]);

  const handleRunMultiProfileAudit = async () => {
    if (!activeDevice || multiProfileBusy) return;
    setMultiProfileBusy(true);
    try {
      const rep = await desktopApi.runMultiProfileAudit();
      setMultiProfileReport(rep);
    } catch (e) {
      pushToast({ level: 'error', en: String(e), vi: String(e) });
    } finally {
      setMultiProfileBusy(false);
    }
  };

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
  }, [deviceAudit, setSelectedHogs]);

  const handleRunAudit = async (resetBaseline = false) => {
    if (!activeDevice || loadingAudit) return;
    setLoadingAudit(true);
    try {
      const report = await desktopApi.runDeviceAudit();
      if (resetBaseline || auditBaselineMemKb === null) {
        setAuditBaseline(report.memAvailableKb, report.activeServicesCount);
      }
      setDeviceAudit(report);
      if (Array.isArray(report.runningProcesses)) {
        setRunningProcesses(report.runningProcesses);
      }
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

  const jumpToInspect = onJumpToInspect;

  return (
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
                <AppleButton
                  variant={deviceAudit && deviceAudit.bloatRamHogs.length > 0 ? 'secondary' : 'primary'}
                  className="min-w-[144px]"
                  loading={loadingAudit}
                  icon={
                    deviceAudit ? (
                      <RefreshCw size={14} className={deviceAudit.bloatRamHogs.length > 0 ? 'text-[var(--text-muted)]' : undefined} />
                    ) : (
                      <Sparkles size={14} />
                    )
                  }
                  onClick={() => void handleRunAudit(!deviceAudit)}
                >
                  {loadingAudit
                    ? t(lang, 'Scanning', 'Đang quét')
                    : deviceAudit
                      ? t(lang, 'Scan Again', 'Quét lại')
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
                      <div className="inline-flex items-center gap-1.5 font-medium tabular-nums">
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
                        <button
                          type="button"
                          aria-label={t(lang, 'Reset comparison baseline', 'Đặt lại mốc so sánh')}
                          title={t(lang, 'Reset comparison baseline', 'Đặt lại mốc so sánh')}
                          onClick={() =>
                            setAuditBaseline(
                              deviceAudit.memAvailableKb,
                              deviceAudit.activeServicesCount,
                            )
                          }
                          className="w-5 h-5 rounded hover:bg-[var(--bg-control)] text-[var(--text-muted)] hover:text-[var(--text-primary)] inline-flex items-center justify-center cursor-pointer transition-colors"
                        >
                          <X size={12} />
                        </button>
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
                      {deviceAudit.bloatRamHogs.length > 0 && (() => {
                        const allHogsSelected =
                          selectedHogCount > 0 &&
                          selectedHogCount === deviceAudit.bloatRamHogs.length;
                        const someHogsSelected =
                          selectedHogCount > 0 &&
                          selectedHogCount < deviceAudit.bloatRamHogs.length;
                        const toggleAllHogs = () => {
                          if (allHogsSelected || someHogsSelected) {
                            setSelectedHogs({});
                          } else {
                            const next: Record<string, true> = {};
                            for (const h of deviceAudit.bloatRamHogs) {
                              next[h.packageId] = true;
                            }
                            setSelectedHogs(next);
                          }
                        };
                        return (
                        <div className="px-4 py-3 flex flex-col gap-2">
                          <div className="flex flex-wrap items-center justify-between gap-2">
                            <div className="flex items-center gap-2.5">
                              <AppleCheckbox
                                size="sm"
                                checked={allHogsSelected}
                                indeterminate={someHogsSelected}
                                ariaLabel={
                                  allHogsSelected || someHogsSelected
                                    ? t(lang, 'Clear selected RAM hogs', 'Bỏ chọn tất cả')
                                    : t(
                                        lang,
                                        `Select all ${deviceAudit.bloatRamHogs.length} preinstalled RAM hogs`,
                                        `Chọn tất cả ${deviceAudit.bloatRamHogs.length} ứng dụng cài sẵn đang ngốn RAM`,
                                      )
                                }
                                title={
                                  allHogsSelected || someHogsSelected
                                    ? t(lang, 'Clear selection', 'Bỏ chọn tất cả')
                                    : t(lang, 'Select all', 'Chọn tất cả')
                                }
                                onChange={toggleAllHogs}
                              />
                              <div className="type-subheadline font-semibold text-[var(--text-primary)]">
                                {t(lang, 'Preinstalled Apps Using RAM', 'Ứng dụng cài sẵn đang ngốn RAM')} (
                                {deviceAudit.bloatRamHogs.length})
                              </div>
                            </div>
                            <AppleButton
                              variant="primary"
                              disabled={selectedHogCount === 0}
                              onClick={handleReviewSelectedHogs}
                            >
                              {t(
                                lang,
                                `Review & Disable (${selectedHogCount})`,
                                `Tắt ${selectedHogCount} ứng dụng đã chọn`,
                              )}
                            </AppleButton>
                          </div>
                          <div className="divide-y divide-[var(--border)]">
                            {deviceAudit.bloatRamHogs.map((item) => (
                              <div
                                key={item.packageId}
                                className="py-2 flex flex-wrap items-center justify-between gap-2 text-[13.5px]"
                              >
                                <div className="flex items-center gap-2.5 min-w-0 flex-1">
                                  <AppleCheckbox
                                    size="sm"
                                    checked={Boolean(selectedHogs[item.packageId])}
                                    onChange={() => toggleHog(item.packageId)}
                                    label=""
                                    aria-label={item.friendlyName}
                                  />
                                  <AppIcon
                                    packageId={item.packageId}
                                    friendlyName={item.friendlyName}
                                    origin={rowByPkg.get(item.packageId)?.origin}
                                    cacheKey={
                                      iconStates[item.packageId]?.status === 'ready'
                                        ? iconStates[item.packageId]?.cacheKey
                                        : undefined
                                    }
                                    size={26}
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
                        );
                      })()}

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
                                <div className="flex items-center gap-2.5 min-w-0 flex-1">
                                  <AppIcon
                                    packageId={item.packageId}
                                    friendlyName={item.friendlyName}
                                    origin={rowByPkg.get(item.packageId)?.origin}
                                    cacheKey={
                                      iconStates[item.packageId]?.status === 'ready'
                                        ? iconStates[item.packageId]?.cacheKey
                                        : undefined
                                    }
                                    size={26}
                                  />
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
                                    {t(lang, 'Remove', 'Gỡ')}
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
                              loading={restrictingAllBg}
                              icon={<ShieldBan size={14} className="text-[var(--text-muted)]" />}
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
                                  <div className="flex items-center gap-2.5 min-w-0 flex-1">
                                    <AppIcon
                                      packageId={item.packageId}
                                      friendlyName={item.friendlyName}
                                      origin={rowByPkg.get(item.packageId)?.origin}
                                      cacheKey={
                                        iconStates[item.packageId]?.status === 'ready'
                                          ? iconStates[item.packageId]?.cacheKey
                                          : undefined
                                      }
                                      size={26}
                                    />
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

          {/* OEM Smart Assistant */}
          {oemReport && oemReport.advisories.length > 0 && (
            <div className="mt-3">
              <h2 className="type-section-label px-1 mb-1.5">
                {t(lang, `OEM Smart Assistant (${oemReport.romLabel})`, `Trợ lý ROM (${oemReport.romLabel})`)}
              </h2>
              <AppleCard padded={false} className="divide-y divide-[var(--border)]">
                {oemReport.advisories.map((adv) => (
                  <div
                    key={adv.id}
                    className="px-4 py-2.5 flex flex-wrap items-center justify-between gap-2.5 text-[13px]"
                  >
                    <div className="min-w-0 flex-1">
                      <div className="flex items-center gap-1.5">
                        <span className="font-semibold text-[var(--text-primary)]">
                          {lang === 'vi' ? adv.titleVi : adv.titleEn}
                        </span>
                        <PillBadge
                          label={
                            adv.severity === 'warning'
                              ? t(lang, 'Notice', 'Lưu ý')
                              : adv.severity === 'action'
                                ? t(lang, 'Suggestion', 'Gợi ý')
                                : t(lang, 'Tip', 'Mẹo')
                          }
                          tone={adv.severity === 'warning' ? 'warning' : 'neutral'}
                        />
                      </div>
                      <p className="type-footnote text-[var(--text-muted)] mt-0.5">
                        {lang === 'vi' ? adv.detailVi : adv.detailEn}
                      </p>
                    </div>
                    {adv.candidatePackages.length > 0 && adv.suggestedAction && (
                      <AppleButton
                        variant="secondary"
                        className="min-w-[144px]"
                        onClick={() => {
                          if (adv.suggestedAction === 'disable') {
                            onRequestDryRun(
                              adv.candidatePackages.map((packageId) => ({
                                packageId,
                                action: 'disable',
                              })),
                            );
                          } else if (adv.suggestedAction === 'tameBalanced') {
                            void desktopApi
                              .applyTamePackages({
                                packageIds: adv.candidatePackages,
                                level: 'Balanced',
                                mode: safetyMode,
                                aggressiveAcknowledged: false,
                              })
                              .catch((e) =>
                                pushToast({ level: 'error', en: String(e), vi: String(e) }),
                              );
                          }
                        }}
                      >
                        {adv.suggestedAction === 'tameBalanced'
                          ? t(lang, 'Limit (Balanced)', 'Giới hạn vừa')
                          : t(lang, 'Review Disable', 'Xem trước tắt')}
                      </AppleButton>
                    )}
                  </div>
                ))}
              </AppleCard>
            </div>
          )}

          {/* Multi-Profile Audit (only shown when device actually has 2+ profiles) */}
          {activeDevice && users.length > 1 && (
            <div className="mt-3">
              <h2 className="type-section-label px-1 mb-1.5">
                {t(lang, 'Multi-Profile Audit (Work / Dual App)', 'Kiểm tra hồ sơ phụ (Ứng dụng kép / Công việc)')}
              </h2>
              <AppleCard padded={false} className="divide-y divide-[var(--border)]">
                <div className="px-4 py-2.5 flex flex-wrap items-center justify-between gap-2.5">
                  <div className="min-w-0 flex-1">
                    <div className="type-body font-medium text-[var(--text-primary)]">
                      {t(
                        lang,
                        `${users.length} profiles detected on this device`,
                        `Phát hiện ${users.length} hồ sơ người dùng trên máy`,
                      )}
                    </div>
                    <p className="type-footnote text-[var(--text-muted)]">
                      {t(
                        lang,
                        'Finds apps you disabled on your main profile that are still running inside Dual Apps or a Work Profile (checked independently, never unlocks locked profiles).',
                        'Tìm ứng dụng bạn đã tắt ở máy chính nhưng vẫn còn chạy ngầm trong Ứng dụng kép hoặc Hồ sơ công việc (kiểm tra độc lập, không tự mở khóa hồ sơ bảo mật).',
                      )}
                    </p>
                  </div>
                  <AppleButton
                    variant="secondary"
                    className="min-w-[144px]"
                    loading={multiProfileBusy}
                    onClick={() => void handleRunMultiProfileAudit()}
                  >
                    {multiProfileBusy
                      ? t(lang, 'Scanning', 'Đang quét')
                      : t(lang, 'Audit Profiles', 'Quét hồ sơ phụ')}
                  </AppleButton>
                </div>
                {multiProfileReport && (
                  <div className="px-4 py-2.5 flex flex-col gap-2 text-[12.5px]">
                    <div className="flex flex-wrap gap-2">
                      {multiProfileReport.profiles.map((p) => (
                        <PillBadge
                          key={p.userId}
                          label={
                            p.accessible
                              ? t(
                                  lang,
                                  `${p.name}: ${p.enabledCount} active · ${p.disabledCount} disabled`,
                                  `${p.name}: ${p.enabledCount} đang bật · ${p.disabledCount} đã tắt`,
                                )
                              : `${p.name}: ${t(lang, 'Locked', 'Đang khóa')}`
                          }
                          tone={p.accessible ? 'neutral' : 'warning'}
                        />
                      ))}
                    </div>
                    {multiProfileReport.dualAppSharedWarnings.map((w, idx) => (
                      <div key={`dual-${idx}`} className="text-[var(--warning)]">
                        • {w.packageId}: {lang === 'vi' ? w.noteVi : w.noteEn}
                      </div>
                    ))}
                    {multiProfileReport.ghostBloatFindings.slice(0, 8).map((g, idx) => (
                      <div
                        key={`ghost-${idx}`}
                        className="flex flex-wrap items-center justify-between gap-2 text-[var(--text-muted)]"
                      >
                        <span className="min-w-0 flex-1">
                          • <span className="font-mono-code text-[var(--text-primary)]">{g.packageId}</span> —{' '}
                          {lang === 'vi' ? g.noteVi : g.noteEn}
                        </span>
                        <AppleButton
                          variant="secondary"
                          size="compact"
                          onClick={() => {
                            void desktopApi
                              .selectUser(g.targetUserId)
                              .then(() => {
                                pushToast({
                                  level: 'info',
                                  en: `Switched to Profile ${g.targetUserId}.`,
                                  vi: `Đã chuyển sang Hồ sơ ${g.targetUserId}.`,
                                });
                                setActiveTab('apps');
                              })
                              .catch((e) =>
                                pushToast({ level: 'error', en: String(e), vi: String(e) }),
                              );
                          }}
                        >
                          {t(lang, `Switch to Profile ${g.targetUserId}`, `Chuyển sang Hồ sơ ${g.targetUserId}`)}
                        </AppleButton>
                      </div>
                    ))}
                  </div>
                )}
              </AppleCard>
            </div>
          )}
        </div>
  );
}
