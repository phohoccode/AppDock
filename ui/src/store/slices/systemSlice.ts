import type {
  AdTrapHitDto,
  ControlPlanPreviewDto,
  DeviceHealthSnapshotDto,
  DeviceLagAuditDto,
  ForegroundOverlayReportDto,
  OtaDriftItemDto,
  QrPairingSessionDto,
  QrPairingStatusDto,
  RunningProcessRamDto,
  TweakPlanPreviewDto,
  UpdateCheckResultDto,
} from '../../types/ipc';
import { nextNotificationId } from '../persistence';
import type {
  ActionCompletionState,
  AppSliceCreator,
  CompletedAppItem,
  SystemSlice,
} from '../types';

export function initialSystemState() {
  return {
    controlPlanPreview: null as ControlPlanPreviewDto | null,
    tweakPlanPreview: null as TweakPlanPreviewDto | null,
    deviceHealth: null as DeviceHealthSnapshotDto | null,
    deviceAudit: null as DeviceLagAuditDto | null,
    auditPssByPkg: {} as Record<string, number>,
    auditBaselineMemKb: null as number | null,
    auditBaselineServices: null as number | null,
    foregroundReport: null as ForegroundOverlayReportDto | null,
    runningProcesses: [] as RunningProcessRamDto[],
    restrictedPackages: {} as Record<string, true>,
    restrictFailedPackages: {} as Record<string, string>,
    actionCompletion: null as ActionCompletionState | null,
    adTrapRunning: false,
    adTrapRemainingSecs: 0,
    adTrapHits: [] as AdTrapHitDto[],
    otaDriftItems: [] as OtaDriftItemDto[],
    otaDriftDismissed: false,
    qrPairingOpen: false,
    qrPairingSession: null as QrPairingSessionDto | null,
    qrPairingStatus: null as QrPairingStatusDto | null,
    updateCheckResult: null as UpdateCheckResultDto | null,
  };
}

export const createSystemSlice: AppSliceCreator<SystemSlice> = (set) => ({
  ...initialSystemState(),

  setControlPlanPreview: (controlPlanPreview) => set({ controlPlanPreview }),
  setTweakPlanPreview: (tweakPlanPreview) => set({ tweakPlanPreview }),
  setDeviceHealth: (deviceHealth) => set({ deviceHealth }),
  setDeviceAudit: (deviceAudit) =>
    set((s) => {
      if (!deviceAudit) return { deviceAudit: null };
      const pssMap: Record<string, number> = { ...s.auditPssByPkg };
      for (const it of [
        ...deviceAudit.bloatRamHogs,
        ...deviceAudit.adwareSuspects,
        ...deviceAudit.backgroundDrainers,
      ]) {
        if (it.pssKb > 0) pssMap[it.packageId] = it.pssKb;
      }
      return { deviceAudit, auditPssByPkg: pssMap };
    }),
  setAuditBaseline: (auditBaselineMemKb, auditBaselineServices) =>
    set({ auditBaselineMemKb, auditBaselineServices }),
  setForegroundReport: (foregroundReport) => set({ foregroundReport }),
  setRunningProcesses: (runningProcesses) => set({ runningProcesses }),
  recordRestrictBackgroundResult: (report, options) =>
    set((s) => {
      const nextRestricted = { ...s.restrictedPackages };
      const nextFailed = { ...s.restrictFailedPackages };
      const nextDetails = { ...s.detailsCache };
      const succeededSet = new Set(report.succeeded);

      for (const pid of report.succeeded) {
        nextRestricted[pid] = true;
        delete nextFailed[pid];
        delete nextDetails[pid];
      }
      for (const f of report.failed) {
        nextFailed[f.packageId] = f.reason;
      }
      for (const b of report.blocked) {
        nextFailed[b.packageId] = b.reason;
      }

      const nextAudit = s.deviceAudit
        ? {
            ...s.deviceAudit,
            backgroundDrainers: s.deviceAudit.backgroundDrainers.filter(
              (d) => !succeededSet.has(d.packageId),
            ),
          }
        : null;

      let nextCompletion = s.actionCompletion;
      const totalAttempted =
        report.succeeded.length + report.failed.length + report.blocked.length;
      if (options?.showCompletionModal && totalAttempted > 0) {
        const nameOf = (pid: string) =>
          s.rows.find((r) => r.packageId === pid)?.friendlyName ?? pid;
        const items: CompletedAppItem[] = [
          ...report.succeeded.map((pid) => ({
            packageId: pid,
            friendlyName: nameOf(pid),
            action: 'restrict',
            status: 'succeeded' as const,
          })),
          ...report.failed.map((f) => ({
            packageId: f.packageId,
            friendlyName: nameOf(f.packageId),
            action: 'restrict',
            status: 'failed' as const,
            errorReason: f.reason,
          })),
          ...report.blocked.map((b) => ({
            packageId: b.packageId,
            friendlyName: nameOf(b.packageId),
            action: 'restrict',
            status: 'blocked' as const,
            errorReason: b.reason,
          })),
        ];
        const okCount = report.succeeded.length;
        const errCount = report.failed.length + report.blocked.length;
        const outcome =
          errCount === 0 ? 'success' : okCount > 0 ? 'partial' : 'error';
        nextCompletion = {
          id: nextNotificationId(),
          kind: 'restrictBackground',
          outcome,
          primaryAction: 'restrict',
          titleEn:
            outcome === 'success'
              ? `Restricted background activity for ${okCount} app(s)`
              : outcome === 'partial'
                ? `Restricted ${okCount} app(s), ${errCount} skipped`
                : `Could not restrict ${errCount} app(s)`,
          titleVi:
            outcome === 'success'
              ? `Đã chặn chạy ngầm thành công ${okCount} ứng dụng`
              : outcome === 'partial'
                ? `Đã chặn ngầm ${okCount} ứng dụng, ${errCount} bỏ qua`
                : `Không thể chặn chạy ngầm ${errCount} ứng dụng`,
          items,
          canRecheckAudit: Boolean(s.deviceAudit),
        };
      }

      return {
        restrictedPackages: nextRestricted,
        restrictFailedPackages: nextFailed,
        detailsCache: nextDetails,
        deviceAudit: nextAudit,
        actionCompletion: nextCompletion,
      };
    }),
  setActionCompletion: (actionCompletion) => set({ actionCompletion }),
  dismissActionCompletion: () => set({ actionCompletion: null }),
  removeRunningProcess: (packageId) =>
    set((s) => ({
      runningProcesses: s.runningProcesses.filter((p) => p.packageId !== packageId),
    })),
  clearAdTrapHits: () => set({ adTrapHits: [] }),
  setOtaDriftDismissed: (otaDriftDismissed) => set({ otaDriftDismissed }),
  setQrPairingOpen: (qrPairingOpen) => set({ qrPairingOpen }),
  setQrPairingSession: (qrPairingSession) => set({ qrPairingSession }),
  setQrPairingStatus: (qrPairingStatus) => set({ qrPairingStatus }),
  setUpdateCheckResult: (updateCheckResult) => set({ updateCheckResult }),

  onAdTrapEvent: (e) =>
    set((s) => ({
      adTrapRunning: e.running,
      adTrapRemainingSecs: e.remainingSecs,
      adTrapHits: e.hit ? [e.hit, ...s.adTrapHits].slice(0, 25) : s.adTrapHits,
    })),
  onOtaDrift: (d) =>
    set((s) => {
      if (d.viewGen !== s.activeViewGen) return s;
      return { otaDriftItems: d.items, otaDriftDismissed: false };
    }),
  onQrPairingStatus: (qrPairingStatus) => set({ qrPairingStatus }),
});
