import type { DeviceDto, ServerInfoDto, UserDto } from '../../types/ipc';
import {
  EMPTY_COUNTS,
  EMPTY_COVERAGE,
  type AppSliceCreator,
  type DeviceSlice,
} from '../types';

export function initialDeviceState() {
  return {
    serverInfo: null as ServerInfoDto | null,
    devices: [] as DeviceDto[],
    unauthorizedSerials: [] as string[],
    activeDevice: null as DeviceDto | null,
    users: [] as UserDto[],
    activeUserId: null as number | null,
    activeViewGen: 0,
    activeSessionGen: 0,
    unresolvedJournalCount: 0,
  };
}

export const createDeviceSlice: AppSliceCreator<DeviceSlice> = (set) => ({
  ...initialDeviceState(),

  onServerReady: (serverInfo) => set({ serverInfo }),
  onDevicesUpdated: (d) =>
    set((s) => {
      const updatedActive = s.activeDevice
        ? (d.devices.find((dev) => dev.physicalSerial === s.activeDevice?.physicalSerial) ??
          s.activeDevice)
        : null;
      return {
        devices: d.devices,
        unauthorizedSerials: d.unauthorizedSerials,
        activeDevice: updatedActive,
      };
    }),
  onDeviceDisconnected: () =>
    set({
      activeDevice: null,
      users: [],
      activeUserId: null,
      rows: [],
      counts: EMPTY_COUNTS,
      dynamicProtections: null,
      coverage: EMPTY_COVERAGE,
      selectedPackages: {},
      focusedPackage: null,
      detailsCache: {},
      detailsErrors: {},
      inspectingPackages: {},
      iconStates: {},
      dryRunLoading: false,
      pendingDryRunItems: null,
      dryRunReport: null,
      loadingPackages: false,
      tweakPlanPreview: null,
      deviceHealth: null,
      deviceAudit: null,
      auditPssByPkg: {},
      auditBaselineMemKb: null,
      auditBaselineServices: null,
      foregroundReport: null,
      runningProcesses: [],
      restrictedPackages: {},
      restrictFailedPackages: {},
      actionCompletion: null,
      adTrapRunning: false,
      adTrapRemainingSecs: 0,
      adTrapHits: [],
      otaDriftItems: [],
      otaDriftDismissed: false,
    }),
  onDeviceSelected: (d) =>
    set((s) => {
      if (d.viewGen < s.activeViewGen) return s;
      return {
        activeViewGen: d.viewGen,
        activeSessionGen: d.sessionGen,
        activeDevice: d.device,
        users: d.users,
        activeUserId: d.preferredUserId,
        unresolvedJournalCount: d.unresolvedJournalCount,
        rows: [],
        counts: EMPTY_COUNTS,
        selectedPackages: {},
        focusedPackage: null,
        detailsCache: {},
        detailsErrors: {},
        inspectingPackages: {},
        iconStates: {},
        controlPlanPreview: null,
        tweakPlanPreview: null,
        deviceHealth: null,
        deviceAudit: null,
        auditPssByPkg: {},
        auditBaselineMemKb: null,
        auditBaselineServices: null,
        foregroundReport: null,
        runningProcesses: [],
        restrictedPackages: {},
        restrictFailedPackages: {},
        actionCompletion: null,
        adTrapRunning: false,
        adTrapRemainingSecs: 0,
        adTrapHits: [],
        otaDriftItems: [],
        otaDriftDismissed: false,
        pendingDryRunItems: null,
        dryRunReport: null,
        activeUndoProposal: null,
        loadingPackages: d.preferredUserId !== null,
        dryRunLoading: false,
      };
    }),
});
