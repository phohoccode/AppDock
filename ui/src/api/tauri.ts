import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { open } from '@tauri-apps/plugin-dialog';
import { getCurrentWindow } from '@tauri-apps/api/window';
import type {
  ActionItemInput,
  BatchRestrictReportDto,
  CatalogStatusDto,
  ControlAction,
  ControlPlanPreviewDto,
  DeviceHealthSnapshotDto,
  DeviceLagAuditDto,
  DryRunReportDto,
  ForegroundOverlayReportDto,
  InstallApksInput,
  QrPairingSessionDto,
  RunningProcessRamDto,
  SafetyMode,
  SystemTweakAction,
  TweakPlanPreviewDto,
  UndoProposalDto,
  UpdateCheckResultDto,
  WirelessServiceDto,
} from '../types/ipc';

export function isTauriRuntime(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

export function iconUrlForKey(cacheKey: string): string {
  return `http://appdock-icon.localhost/${cacheKey}`;
}

export const desktopApi = {
  refreshDevices: () => invoke<void>('refresh_devices'),
  selectDevice: (physicalSerial: string) => invoke<void>('select_device', { physicalSerial }),
  selectUser: (userId: number) => invoke<void>('select_user', { userId }),
  inspectPackage: (packageId: string) => invoke<void>('inspect_package', { packageId }),
  requestPackageIcon: (packageId: string, baseApkPath: string, force: boolean) =>
    invoke<void>('request_package_icon', { packageId, baseApkPath, force }),

  buildDryRun: (input: {
    mode: SafetyMode;
    downgradeSystemUninstall: boolean;
    items: ActionItemInput[];
  }) => invoke<DryRunReportDto>('build_dry_run', { input }),

  executePlan: (input: {
    planId: string;
    expertModeAcknowledged: boolean;
    systemUninstallAcknowledged: boolean;
    userDataLossAcknowledged: boolean;
    captureSnapshotFirst: boolean;
  }) => invoke<void>('execute_plan', { input }),

  cancelActiveBatch: () => invoke<boolean>('cancel_active_batch'),
  reconcileJournal: () => invoke<void>('reconcile_journal'),
  buildUndo: (opId: string) => invoke<UndoProposalDto>('build_undo', { opId }),
  refreshHistory: () => invoke<void>('refresh_history'),

  installApks: (input: InstallApksInput) => invoke<void>('install_apks', { input }),
  exportPackageApk: (input: { packageId: string; destDir: string; splitFolder: boolean }) =>
    invoke<void>('export_package_apk', { input }),
  launchPackage: (packageId: string) => invoke<void>('launch_package', { packageId }),
  forceStopPackage: (packageId: string) => invoke<void>('force_stop_package', { packageId }),

  getCatalogStatus: () => invoke<CatalogStatusDto>('get_catalog_status'),
  downloadUadCatalog: (consentAcknowledged: boolean) =>
    invoke<void>('download_uad_catalog', { consentAcknowledged }),
  setExternalCatalogEnabled: (enabled: boolean) =>
    invoke<void>('set_external_catalog_enabled', { enabled }),
  removeExternalCatalog: () => invoke<void>('remove_external_catalog'),

  connectWifi: (endpoint: string) => invoke<void>('connect_wifi', { endpoint }),
  pairWireless: (endpoint: string, code: string) =>
    invoke<void>('pair_wireless', { endpoint, code }),
  discoverWirelessDevices: () => invoke<WirelessServiceDto[]>('discover_wireless_devices'),

  buildControlPlan: (input: { packageId: string; mode: SafetyMode; action: ControlAction }) =>
    invoke<ControlPlanPreviewDto>('build_control_plan', { input }),
  executeControlPlan: (input: {
    planId: string;
    dataLossAcknowledged: boolean;
    expertAcknowledged: boolean;
  }) => invoke<string>('execute_control_plan', { input }),
  openAppInfo: (packageId: string) => invoke<void>('open_app_info', { packageId }),
  checkAppUpdate: () => invoke<UpdateCheckResultDto>('check_app_update'),
  openExternalUrl: (url: string) => invoke<void>('open_external_url', { url }),

  // System Tools (strictly safety-gated in Rust)
  probeDeviceHealth: () => invoke<DeviceHealthSnapshotDto>('probe_device_health'),
  findPopupAdCulprit: () => invoke<ForegroundOverlayReportDto>('find_popup_ad_culprit'),
  loadRunningProcesses: () => invoke<RunningProcessRamDto[]>('load_running_processes'),
  buildTweakPlan: (action: SystemTweakAction) =>
    invoke<TweakPlanPreviewDto>('build_tweak_plan', { action }),
  executeTweakPlan: (planId: string) => invoke<void>('execute_tweak_plan', { planId }),
  batchRestrictBackground: (input: { packageIds: string[]; mode: SafetyMode }) =>
    invoke<BatchRestrictReportDto>('batch_restrict_background', { input }),
  runDeviceAudit: () => invoke<DeviceLagAuditDto>('run_device_audit'),
  startLiveAdTrap: (durationSecs = 30) => invoke<void>('start_live_ad_trap', { durationSecs }),
  stopLiveAdTrap: () => invoke<void>('stop_live_ad_trap'),
  startQrPairing: () => invoke<QrPairingSessionDto>('start_qr_pairing'),
  cancelQrPairing: () => invoke<void>('cancel_qr_pairing'),

  // Native OS file/folder pickers
  pickApkFiles: async (): Promise<string[] | null> => {
    const res = await open({
      multiple: true,
      filters: [{ name: 'Android Packages', extensions: ['apk', 'apks', 'xapk', 'apkm'] }],
    });
    if (!res) return null;
    return Array.isArray(res) ? res : [res];
  },
  pickFolder: async (): Promise<string | null> => {
    const res = await open({ directory: true, multiple: false });
    return typeof res === 'string' ? res : null;
  },

  listenEvent: <T>(event: string, handler: (payload: T) => void): Promise<UnlistenFn> =>
    listen<T>(event, (ev) => handler(ev.payload)),

  window: {
    minimize: () => (isTauriRuntime() ? getCurrentWindow().minimize() : Promise.resolve()),
    toggleMaximize: () =>
      isTauriRuntime() ? getCurrentWindow().toggleMaximize() : Promise.resolve(),
    isMaximized: () =>
      isTauriRuntime() ? getCurrentWindow().isMaximized() : Promise.resolve(false),
    close: () => (isTauriRuntime() ? getCurrentWindow().close() : Promise.resolve()),
    startDragging: () =>
      isTauriRuntime() ? getCurrentWindow().startDragging() : Promise.resolve(),
    onFocusChanged: async (cb: (focused: boolean) => void): Promise<UnlistenFn> => {
      if (isTauriRuntime()) {
        return getCurrentWindow().onFocusChanged((ev) => cb(ev.payload));
      }
      const onFocus = () => cb(true);
      const onBlur = () => cb(false);
      window.addEventListener('focus', onFocus);
      window.addEventListener('blur', onBlur);
      return () => {
        window.removeEventListener('focus', onFocus);
        window.removeEventListener('blur', onBlur);
      };
    },
    onResized: async (cb: () => void): Promise<UnlistenFn> => {
      if (isTauriRuntime()) {
        return getCurrentWindow().onResized(() => cb());
      }
      window.addEventListener('resize', cb);
      return () => window.removeEventListener('resize', cb);
    },
    onDragDropEvent: async (
      cb: (ev: { type: 'enter' | 'over' | 'drop' | 'leave'; paths?: string[] }) => void,
    ): Promise<UnlistenFn> => {
      if (isTauriRuntime()) {
        return getCurrentWindow().onDragDropEvent((ev) => {
          const p = ev.payload;
          if (p.type === 'enter' || p.type === 'drop') {
            cb({ type: p.type, paths: p.paths });
          } else if (p.type === 'leave') {
            cb({ type: 'leave' });
          } else {
            cb({ type: 'over' });
          }
        });
      }
      return () => {};
    },
  },
};
