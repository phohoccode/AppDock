import type { StateCreator } from 'zustand';
import type {
  ActionItemInput,
  ActiveTaskDto,
  AdTrapEventDto,
  AdTrapHitDto,
  ApkInstallStatusDto,
  ApkPreInstallCheckDto,
  BatchFinishedDto,
  BatchProgressDto,
  BatchRestrictReportDto,
  CatalogInfoDto,
  CategoryFilter,
  ClassificationTier,
  ControlPlanPreviewDto,
  CountsDto,
  CoverageDto,
  DeviceDto,
  DeviceHealthSnapshotDto,
  DeviceLagAuditDto,
  DeviceSelectedDto,
  DevicesUpdatedDto,
  DryRunReportDto,
  DynamicProtectionDto,
  FontScale,
  ForegroundOverlayReportDto,
  HistoryLoadedDto,
  HistoryOperationDto,
  IconEventDto,
  Language,
  NavTab,
  NoticeDto,
  OriginFilter,
  OtaDriftDto,
  OtaDriftItemDto,
  PackageDeltaDto,
  PackageDetailsDto,
  PackageDetailsErrorDto,
  PackageRowDto,
  PackageStoppedDto,
  PackagesLoadedDto,
  QrPairingSessionDto,
  QrPairingStatusDto,
  RunningProcessRamDto,
  SafetyMode,
  ServerInfoDto,
  SortColumn,
  StatusFilter,
  ThemeMode,
  TweakPlanPreviewDto,
  UndoProposalDto,
  UpdateCheckResultDto,
  UserDto,
  UtilitySheet,
} from '../types/ipc';

export interface ToastItem {
  id: number;
  level: 'info' | 'success' | 'error';
  en: string;
  vi: string;
}

export interface CompletedAppItem {
  packageId: string;
  friendlyName: string;
  action: string;
  detail?: string;
  status: 'succeeded' | 'failed' | 'blocked';
  failureCategory?:
    | 'oemBlocked'
    | 'deepSleeping'
    | 'stateChanged'
    | 'connectionLost'
    | 'failed';
  errorReason?: string;
  technicalDetail?: string | null;
}

export interface ActionCompletionState {
  id: number;
  kind: 'batch' | 'apkInstall' | 'restrictBackground';
  outcome: 'success' | 'partial' | 'cancelled' | 'error';
  primaryAction?: string;
  titleEn: string;
  titleVi: string;
  subtitleEn?: string;
  subtitleVi?: string;
  reclaimedEstKb?: number;
  items: CompletedAppItem[];
  opId?: string;
  canUndo?: boolean;
  canRecheckAudit?: boolean;
}

export interface IconState {
  status: 'ready' | 'tooLarge' | 'unavailable';
  cacheKey?: string;
  sizeBytes?: number;
}

export interface BatchProgressUi {
  running: boolean;
  preparingSnapshot: boolean;
  cancelRequested: boolean;
  stepIndex: number;
  totalSteps: number;
  completedSteps: number;
  succeeded: number;
  failed: number;
  packageId: string | null;
  friendlyName: string | null;
  action: string | null;
}

export type SystemToolId = 'lag' | 'adtrap' | 'vitals' | 'dns';
export type SettingsSectionId = 'general' | 'wireless' | 'catalog' | 'diagnostics';

export interface PersistedPrefs {
  lang: Language;
  theme: ThemeMode;
  fontScale: FontScale;
  soundEnabled: boolean;
  reducedEffects: boolean;
  sidebarCollapsed: boolean;
  inspectorOpen: boolean;
  inspectorWidth: number;
  includeCommunitySafeToClean: boolean;
}

export const ALL_TIERS: ClassificationTier[] = [
  'recommended',
  'optional',
  'advanced',
  'expert',
  'unsafe',
  'unknown',
];

export const DEFAULT_TIER_FILTERS = Object.fromEntries(
  ALL_TIERS.map((t) => [t, true]),
) as Record<ClassificationTier, boolean>;

export const EMPTY_COUNTS: CountsDto = {
  total: 0,
  user: 0,
  system: 0,
  updatedSystem: 0,
  enabled: 0,
  disabled: 0,
  uninstalledForUser: 0,
};

export const EMPTY_COVERAGE: CoverageDto = {
  totalPackages: 0,
  classifiedPackages: 0,
  unknownPackages: 0,
  classifiedPercent: 0,
  recommended: 0,
  optional: 0,
  advanced: 0,
  expert: 0,
  unsafeTier: 0,
  conflictCount: 0,
};

export const EMPTY_BATCH: BatchProgressUi = {
  running: false,
  preparingSnapshot: false,
  cancelRequested: false,
  stepIndex: 0,
  totalSteps: 0,
  completedSteps: 0,
  succeeded: 0,
  failed: 0,
  packageId: null,
  friendlyName: null,
  action: null,
};

export interface PrefsSlice {
  lang: Language;
  theme: ThemeMode;
  fontScale: FontScale;
  soundEnabled: boolean;
  reducedEffects: boolean;
  windowFocused: boolean;
  windowMaximized: boolean;
  activeTab: NavTab;
  activeUtilitySheet: UtilitySheet;
  safetyMode: SafetyMode;
  includeCommunitySafeToClean: boolean;
  sidebarCollapsed: boolean;
  inspectorOpen: boolean;
  inspectorWidth: number;
  systemTool: SystemToolId;
  settingsSection: SettingsSectionId;
  toasts: ToastItem[];

  setLang: (lang: Language) => void;
  setTheme: (theme: ThemeMode) => void;
  setFontScale: (scale: FontScale) => void;
  setSoundEnabled: (v: boolean) => void;
  setWindowFocused: (v: boolean) => void;
  setWindowMaximized: (v: boolean) => void;
  setActiveTab: (tab: NavTab) => void;
  setActiveUtilitySheet: (sheet: UtilitySheet) => void;
  setSafetyMode: (mode: SafetyMode) => void;
  setIncludeCommunitySafeToClean: (v: boolean) => void;
  setSidebarCollapsed: (v: boolean) => void;
  setInspectorOpen: (v: boolean) => void;
  setInspectorWidth: (w: number) => void;
  setSystemTool: (tool: SystemToolId) => void;
  setSettingsSection: (sec: SettingsSectionId) => void;
  pushToast: (notice: NoticeDto) => void;
  pushErrorToast: (err: unknown) => void;
  dismissToast: (id: number) => void;
}

export interface DeviceSlice {
  serverInfo: ServerInfoDto | null;
  devices: DeviceDto[];
  unauthorizedSerials: string[];
  activeDevice: DeviceDto | null;
  users: UserDto[];
  activeUserId: number | null;
  activeViewGen: number;
  activeSessionGen: number;
  unresolvedJournalCount: number;

  onServerReady: (info: ServerInfoDto) => void;
  onDevicesUpdated: (d: DevicesUpdatedDto) => void;
  onDeviceDisconnected: () => void;
  onDeviceSelected: (d: DeviceSelectedDto) => void;
}

export interface PackagesSlice {
  rows: PackageRowDto[];
  counts: CountsDto;
  dynamicProtections: DynamicProtectionDto | null;
  coverage: CoverageDto;
  loadingPackages: boolean;

  searchQuery: string;
  categoryFilter: CategoryFilter;
  originFilter: OriginFilter;
  statusFilter: StatusFilter;
  tierFilters: Record<ClassificationTier, boolean>;
  sortCol: SortColumn;
  sortAsc: boolean;

  selectedPackages: Record<string, true>;
  focusedPackage: string | null;
  detailsCache: Record<string, PackageDetailsDto>;
  detailsErrors: Record<string, string>;
  inspectingPackages: Record<string, true>;
  iconStates: Record<string, IconState>;

  setLoadingPackages: (v: boolean) => void;
  setSearchQuery: (q: string) => void;
  setCategoryFilter: (f: CategoryFilter) => void;
  setOriginFilter: (f: OriginFilter) => void;
  setStatusFilter: (f: StatusFilter) => void;
  toggleTierFilter: (tier: ClassificationTier) => void;
  selectOnlyTier: (tier: ClassificationTier | null) => void;
  resetFilters: () => void;
  toggleSort: (col: SortColumn) => void;
  toggleSelectPackage: (pid: string) => void;
  selectVisibleEligible: (visibleIds: string[]) => void;
  selectAllSafeRecommended: (visibleIds: string[]) => void;
  clearSelection: () => void;
  setFocusedPackage: (pid: string | null, openInspector?: boolean) => void;
  markInspecting: (pid: string) => void;
  clearDetailsError: (pid: string) => void;
  clearIconStateFor: (pid: string) => void;

  onPackagesLoaded: (p: PackagesLoadedDto) => void;
  onPackagesReclassified: (p: { viewGen: number; rows: PackageRowDto[]; coverage: CoverageDto }) => void;
  onPackageDelta: (d: PackageDeltaDto) => void;
  onPackageStopped: (p: PackageStoppedDto) => void;
  onPackageDetails: (d: { viewGen: number; details: PackageDetailsDto }) => void;
  onPackageDetailsError: (d: PackageDetailsErrorDto) => void;
  onIconEvent: (e: IconEventDto) => void;
  onIconEventsBatch: (events: IconEventDto[]) => void;
  onIconCacheCleared: () => void;
}

export interface ExecutionSlice {
  dryRunLoading: boolean;
  pendingDryRunItems: ActionItemInput[] | null;
  dryRunReport: DryRunReportDto | null;
  batchProgress: BatchProgressUi;
  apkInstall: ApkInstallStatusDto;
  apkInstallCancelRequested: boolean;
  pendingApkInstall: ApkPreInstallCheckDto | null;
  activeTask: ActiveTaskDto | null;

  historyOperations: HistoryOperationDto[];
  activeUndoProposal: UndoProposalDto | null;
  installedCatalogs: CatalogInfoDto[];
  catalogUpdating: boolean;
  uadBannerDismissed: boolean;

  setDryRunLoading: (v: boolean) => void;
  setPendingDryRunItems: (items: ActionItemInput[] | null) => void;
  setDryRunReport: (r: DryRunReportDto | null) => void;
  setCancelRequested: (v: boolean) => void;
  setApkInstallCancelRequested: (v: boolean) => void;
  setPendingApkInstall: (v: ApkPreInstallCheckDto | null) => void;
  setUadBannerDismissed: (v: boolean) => void;
  setActiveUndoProposal: (u: UndoProposalDto | null) => void;

  onBatchProgress: (p: BatchProgressDto) => void;
  onBatchFinished: (f: BatchFinishedDto) => void;
  onApkInstall: (s: ApkInstallStatusDto) => void;
  onTaskBusy: (t: ActiveTaskDto) => void;
  onHistoryLoaded: (h: HistoryLoadedDto) => void;
  onJournalReconciled: (payload?: { unresolvedCount?: number }) => void;
  onCatalogStatus: (c: { installedCatalogs: CatalogInfoDto[]; updating: boolean }) => void;
}

export interface SystemSlice {
  controlPlanPreview: ControlPlanPreviewDto | null;
  tweakPlanPreview: TweakPlanPreviewDto | null;
  deviceHealth: DeviceHealthSnapshotDto | null;
  deviceAudit: DeviceLagAuditDto | null;
  auditPssByPkg: Record<string, number>;
  auditBaselineMemKb: number | null;
  auditBaselineServices: number | null;
  foregroundReport: ForegroundOverlayReportDto | null;
  runningProcesses: RunningProcessRamDto[];
  restrictedPackages: Record<string, true>;
  restrictFailedPackages: Record<string, string>;
  actionCompletion: ActionCompletionState | null;
  adTrapRunning: boolean;
  adTrapRemainingSecs: number;
  adTrapHits: AdTrapHitDto[];
  otaDriftItems: OtaDriftItemDto[];
  otaDriftDismissed: boolean;
  qrPairingOpen: boolean;
  qrPairingSession: QrPairingSessionDto | null;
  qrPairingStatus: QrPairingStatusDto | null;
  updateCheckResult: UpdateCheckResultDto | null;

  setControlPlanPreview: (plan: ControlPlanPreviewDto | null) => void;
  setTweakPlanPreview: (plan: TweakPlanPreviewDto | null) => void;
  setDeviceHealth: (h: DeviceHealthSnapshotDto | null) => void;
  setDeviceAudit: (a: DeviceLagAuditDto | null) => void;
  setAuditBaseline: (memKb: number | null, services: number | null) => void;
  setForegroundReport: (r: ForegroundOverlayReportDto | null) => void;
  setRunningProcesses: (list: RunningProcessRamDto[]) => void;
  recordRestrictBackgroundResult: (
    report: BatchRestrictReportDto,
    options?: { showCompletionModal?: boolean },
  ) => void;
  setActionCompletion: (c: ActionCompletionState | null) => void;
  dismissActionCompletion: () => void;
  removeRunningProcess: (packageId: string) => void;
  clearAdTrapHits: () => void;
  setOtaDriftDismissed: (v: boolean) => void;
  setQrPairingOpen: (v: boolean) => void;
  setQrPairingSession: (s: QrPairingSessionDto | null) => void;
  setQrPairingStatus: (s: QrPairingStatusDto | null) => void;
  setUpdateCheckResult: (res: UpdateCheckResultDto | null) => void;

  onAdTrapEvent: (e: AdTrapEventDto) => void;
  onOtaDrift: (d: OtaDriftDto) => void;
  onQrPairingStatus: (s: QrPairingStatusDto) => void;
}

export type AppStoreState = PrefsSlice &
  DeviceSlice &
  PackagesSlice &
  ExecutionSlice &
  SystemSlice;

export type AppSliceCreator<T> = StateCreator<AppStoreState, [], [], T>;
