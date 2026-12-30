import { useCallback, useEffect, useMemo, useState } from 'react';
import { Play, Power, Smartphone, Tv } from 'lucide-react';
import { motion } from 'motion/react';
import { desktopApi } from '../api/tauri';
import { formatFormFactor, isTvFormFactor, t } from '../lib/i18n';
import { INSTANT_TRANSITION, SPRING_GENTLE } from '../lib/motion';
import { useAppStore } from '../store/useAppStore';
import type { ActionItemInput, SystemTweakAction, TvLauncherWizardReportDto } from '../types/ipc';
import { AppleButton, AppleCard, PillBadge } from '../components/AppleControls';
import { AdTrapPanel } from './system/AdTrapPanel';
import { DeviceVitalsPanel } from './system/DeviceVitalsPanel';
import { LagAuditPanel } from './system/LagAuditPanel';
import { PrivateDnsPanel } from './system/PrivateDnsPanel';
import { ProcessesPanel } from './system/ProcessesPanel';
import { SystemToolSidebar } from './system/SystemToolSidebar';

export function SystemPage({
  onRequestDryRun,
}: {
  onRequestDryRun: (items: ActionItemInput[]) => void;
}) {
  const lang = useAppStore((s) => s.lang);
  const reduced = useAppStore((s) => s.reducedEffects);
  const activeDevice = useAppStore((s) => s.activeDevice);
  const rows = useAppStore((s) => s.rows);
  const deviceHealth = useAppStore((s) => s.deviceHealth);
  const setDeviceHealth = useAppStore((s) => s.setDeviceHealth);
  const safetyMode = useAppStore((s) => s.safetyMode);
  const recordRestrictBackgroundResult = useAppStore((s) => s.recordRestrictBackgroundResult);
  const setTweakPlanPreview = useAppStore((s) => s.setTweakPlanPreview);
  const setFocusedPackage = useAppStore((s) => s.setFocusedPackage);
  const setInspectorOpen = useAppStore((s) => s.setInspectorOpen);
  const setActiveTab = useAppStore((s) => s.setActiveTab);
  const systemTool = useAppStore((s) => s.systemTool);
  const pushToast = useAppStore((s) => s.pushToast);

  const [loadingHealth, setLoadingHealth] = useState(false);
  const [selectedHogs, setSelectedHogs] = useState<Record<string, true>>({});
  const [restrictingPkg, setRestrictingPkg] = useState<string | null>(null);
  const [tweakBusy, setTweakBusy] = useState(false);
  const [customDns, setCustomDns] = useState('');
  const [tvWizardBusy, setTvWizardBusy] = useState(false);
  const [tvWizardReport, setTvWizardReport] = useState<TvLauncherWizardReportDto | null>(null);

  const isTvDevice = Boolean(
    activeDevice?.isTvEnvironment || isTvFormFactor(activeDevice?.formFactor),
  );

  const refreshTvWizard = useCallback(async () => {
    if (!activeDevice || !isTvDevice || tvWizardBusy) return;
    setTvWizardBusy(true);
    try {
      const rep = await desktopApi.inspectTvLauncherWizard();
      setTvWizardReport(rep);
    } catch (e) {
      pushToast({ level: 'error', en: String(e), vi: String(e) });
    } finally {
      setTvWizardBusy(false);
    }
  }, [activeDevice, isTvDevice, tvWizardBusy, pushToast]);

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

  useEffect(() => {
    if (activeDevice && systemTool === 'vitals') {
      void desktopApi
        .probeDeviceHealth()
        .then((h) => setDeviceHealth(h))
        .catch(() => undefined);
    }
  }, [activeDevice, systemTool, setDeviceHealth]);

  const requestTweak = useCallback(
    async (action: SystemTweakAction) => {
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
    },
    [activeDevice, tweakBusy, setTweakPlanPreview, pushToast],
  );

  const jumpToInspect = useCallback(
    (packageId: string) => {
      setFocusedPackage(packageId);
      setInspectorOpen(true);
      setActiveTab('apps');
    },
    [setFocusedPackage, setInspectorOpen, setActiveTab],
  );

  const handleRestrictSingle = useCallback(
    async (packageId: string) => {
      if (restrictingPkg) return;
      setRestrictingPkg(packageId);
      try {
        const report = await desktopApi.batchRestrictBackground({
          packageIds: [packageId],
          mode: safetyMode,
        });
        recordRestrictBackgroundResult(report, { showCompletionModal: false });
        if (report.succeeded.includes(packageId)) {
          void desktopApi.inspectPackage(packageId).catch(() => undefined);
        }
      } catch (e) {
        pushToast({ level: 'error', en: String(e), vi: String(e) });
      } finally {
        setRestrictingPkg(null);
      }
    },
    [restrictingPkg, safetyMode, recordRestrictBackgroundResult, pushToast],
  );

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

  return (
    <div className="flex-1 min-w-0 h-full flex overflow-hidden bg-[var(--bg-canvas)]">
      <SystemToolSidebar />

      <div className="flex-1 min-w-0 h-full overflow-hidden px-6 py-5 bg-[var(--bg-canvas)] flex flex-col">
        <div className="w-full max-w-[960px] mx-auto flex-1 min-h-0 flex flex-col gap-4 overflow-hidden">
          <div className="shrink-0 flex flex-wrap items-center justify-between gap-2 pb-3 border-b border-[var(--border)]">
            <div>
              <h1 className="type-title-1 text-[var(--text-primary)]">
                {t(lang, 'System', 'Hệ thống')}
              </h1>
              <p className="type-footnote text-[var(--text-muted)] mt-0.5 tabular-nums">
                {activeDevice.displayName}
                {activeDevice.formFactor && activeDevice.formFactor !== 'unknown'
                  ? ` · ${formatFormFactor(activeDevice.formFactor, lang)}`
                  : ''}{' '}
                · Android {activeDevice.androidRelease} (SDK {activeDevice.sdkInt})
                {deviceHealth?.securityPatch
                  ? ` · ${t(lang, 'Security', 'Bản vá')} ${deviceHealth.securityPatch}`
                  : ''}
              </p>
            </div>

            <div className="flex items-center gap-2">
              <AppleButton
                variant="secondary"
                loading={tweakBusy}
                icon={<Power size={14} className="text-[var(--text-muted)]" />}
                onClick={() => void requestTweak({ kind: 'safeReboot', target: 'normal' })}
              >
                {t(lang, 'Reboot', 'Khởi động lại')}
              </AppleButton>
            </div>
          </div>

          <motion.div
            key={systemTool}
            initial={reduced ? false : { opacity: 0, y: 8 }}
            animate={{ opacity: 1, y: 0 }}
            transition={reduced ? INSTANT_TRANSITION : SPRING_GENTLE}
            className="flex-1 min-h-0 flex flex-col overflow-hidden"
          >
            {systemTool === 'lag' && (
              <div className="flex-1 min-h-0 overflow-y-auto pb-4 flex flex-col gap-4">
              {isTvDevice && (
                <div>
                  <h2 className="type-section-label px-1 mb-1.5">
                    {t(lang, 'Android TV Home Replacement', 'Đổi Màn hình chính (Launcher) TV')}
                  </h2>
                  <AppleCard padded={false} className="divide-y divide-[var(--border)]">
                    <div className="px-4 py-3 flex flex-wrap items-center justify-between gap-2.5">
                      <div className="flex items-start gap-2.5 min-w-0 flex-1">
                        <Tv size={16} className="text-[var(--accent)] shrink-0 mt-0.5" />
                        <div className="min-w-0">
                          <div className="type-body font-medium text-[var(--text-primary)]">
                            {t(
                              lang,
                              'Safe TV Home Replacement (Zero Black-Screen Risk)',
                              'Đổi Màn hình chính TV an toàn (Không đen màn hình)',
                            )}
                          </div>
                          <p className="type-footnote text-[var(--text-muted)]">
                            {t(
                              lang,
                              'Verifies your alternative launcher is enabled and set as Active Home before allowing Disable of stock launcher.',
                              'Kiểm tra Launcher thay thế đang bật và đã đặt làm Màn hình chính trước khi cho phép Tắt launcher gốc.',
                            )}
                          </p>
                        </div>
                      </div>
                      <AppleButton
                        variant="secondary"
                        className="min-w-[144px]"
                        loading={tvWizardBusy}
                        onClick={() => void refreshTvWizard()}
                      >
                        {tvWizardBusy
                          ? t(lang, 'Checking', 'Đang kiểm tra')
                          : t(lang, 'Check TV Launcher State', 'Kiểm tra Launcher TV')}
                      </AppleButton>
                    </div>
                    {tvWizardReport && (
                      <div className="px-4 py-3 flex flex-col gap-2 text-[12.5px]">
                        <div className="flex flex-wrap items-center gap-2">
                          <PillBadge
                            label={`${t(lang, 'Active Home', 'Màn hình chính hiện tại')}: ${tvWizardReport.activeLauncher ?? '-'}`}
                            tone={tvWizardReport.readyToDisableStock ? 'success' : 'neutral'}
                          />
                          <PillBadge
                            label={
                              tvWizardReport.protectionVerified
                                ? t(lang, 'TV Protections Verified', 'Đã xác minh bảo vệ TV')
                                : t(lang, 'Protections Unverified', 'Chưa xác minh bảo vệ')
                            }
                            tone={tvWizardReport.protectionVerified ? 'success' : 'warning'}
                          />
                        </div>
                        {tvWizardReport.alternativeLaunchers.length > 0 && (
                          <div className="flex flex-wrap items-center gap-1.5">
                            {tvWizardReport.alternativeLaunchers.map((alt) => (
                              <AppleButton
                                key={alt.packageId}
                                variant="secondary"
                                size="compact"
                                icon={<Play size={12} />}
                                onClick={() =>
                                  void desktopApi
                                    .launchPackage(alt.packageId)
                                    .catch((e) =>
                                      pushToast({ level: 'error', en: String(e), vi: String(e) }),
                                    )
                                }
                              >
                                {t(lang, `Test ${alt.packageId}`, `Mở thử ${alt.packageId}`)}
                              </AppleButton>
                            ))}
                          </div>
                        )}
                        {(tvWizardReport.blockerReasonEn || tvWizardReport.blockerReasonVi) && (
                          <div className="text-[var(--warning)]">
                            {lang === 'vi'
                              ? tvWizardReport.blockerReasonVi
                              : tvWizardReport.blockerReasonEn}
                          </div>
                        )}
                        <div className="text-[var(--text-muted)]">
                          {lang === 'vi'
                            ? tvWizardReport.recoveryNoteVi
                            : tvWizardReport.recoveryNoteEn}
                        </div>
                        {tvWizardReport.readyToDisableStock &&
                          tvWizardReport.disableStockCandidates.length > 0 && (
                            <div>
                              <AppleButton
                                variant="primary"
                                size="compact"
                                onClick={() =>
                                  onRequestDryRun(
                                    tvWizardReport.disableStockCandidates.map((packageId) => ({
                                      packageId,
                                      action: 'disable',
                                    })),
                                  )
                                }
                              >
                                {t(
                                  lang,
                                  'Review Disable Stock Launcher',
                                  'Xem trước tắt Launcher gốc',
                                )}
                              </AppleButton>
                            </div>
                          )}
                      </div>
                    )}
                  </AppleCard>
                </div>
              )}
              <LagAuditPanel
                selectedHogs={selectedHogs}
                setSelectedHogs={setSelectedHogs}
                restrictingPkg={restrictingPkg}
                onRestrictSingle={handleRestrictSingle}
                onRequestDryRun={onRequestDryRun}
                onJumpToInspect={jumpToInspect}
              />
              <ProcessesPanel
                rowByPkg={rowByPkg}
                rowMap={rowMap}
                restrictingPkg={restrictingPkg}
                onRestrictSingle={handleRestrictSingle}
                onJumpToInspect={jumpToInspect}
              />
            </div>
          )}

          {systemTool === 'vitals' && <DeviceVitalsPanel />}

          {systemTool === 'adtrap' && (
            <AdTrapPanel
              rowByPkg={rowByPkg}
              rowMap={rowMap}
              onRequestDryRun={onRequestDryRun}
              onJumpToInspect={jumpToInspect}
            />
          )}

            {systemTool === 'dns' && (
              <PrivateDnsPanel
                customDns={customDns}
                setCustomDns={setCustomDns}
                tweakBusy={tweakBusy}
                onRequestTweak={requestTweak}
              />
            )}
          </motion.div>
        </div>
      </div>
    </div>
  );
}
