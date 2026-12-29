import { create } from 'zustand';
import { isEligibleSafeToClean } from '../lib/i18n';
import type {
  ActionItemInput,
  ActiveTaskDto,
  AdTrapEventDto,
  AdTrapHitDto,
  ApkInstallStatusDto,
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
  errorReason?: string;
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

const ALL_TIERS: ClassificationTier[] = [
  'recommended',
  'optional',
  'advanced',
  'expert',
  'unsafe',
  'unknown',
];

const EMPTY_COUNTS: CountsDto = {
  total: 0,
  user: 0,
  system: 0,
  updatedSystem: 0,
  enabled: 0,
  disabled: 0,
  uninstalledForUser: 0,
};

const EMPTY_COVERAGE: CoverageDto = {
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

const EMPTY_BATCH: BatchProgressUi = {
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

const PREFS_STORAGE_KEY = 'appdock.ui.prefs.v2';

export const DEFAULT_INSPECTOR_WIDTH = 360;
export const MIN_INSPECTOR_WIDTH = 300;
export const MAX_INSPECTOR_WIDTH = 480;

export function clampInspectorWidth(w: number): number {
  if (!Number.isFinite(w)) return DEFAULT_INSPECTOR_WIDTH;
  return Math.max(MIN_INSPECTOR_WIDTH, Math.min(MAX_INSPECTOR_WIDTH, Math.round(w)));
}

export type SystemToolId = 'lag' | 'adtrap' | 'vitals' | 'dns' | 'processes';
export type SettingsSectionId = 'general' | 'wireless' | 'catalog' | 'diagnostics';

interface PersistedPrefs {
  lang: Language;
  theme: ThemeMode;
  reducedEffects: boolean;
  sidebarCollapsed: boolean;
  inspectorOpen: boolean;
  inspectorWidth: number;
  includeCommunitySafeToClean: boolean;
}

function loadPersistedPrefs(): PersistedPrefs {
  const defaults: PersistedPrefs = {
    lang: 'en',
    theme: 'system',
    reducedEffects: false,
    sidebarCollapsed: false,
    inspectorOpen: true,
    inspectorWidth: DEFAULT_INSPECTOR_WIDTH,
    includeCommunitySafeToClean: false,
  };
  if (typeof window === 'undefined') return defaults;
  try {
    const raw = window.localStorage.getItem(PREFS_STORAGE_KEY);
    if (!raw) return defaults;
    const parsed = JSON.parse(raw) as Partial<PersistedPrefs>;
    return {
      lang: parsed.lang === 'vi' || parsed.lang === 'en' ? parsed.lang : defaults.lang,
      theme:
        parsed.theme === 'system' || parsed.theme === 'light' || parsed.theme === 'dark'
          ? parsed.theme
          : defaults.theme,
      reducedEffects:
        typeof parsed.reducedEffects === 'boolean'
          ? parsed.reducedEffects
          : defaults.reducedEffects,
      sidebarCollapsed:
        typeof parsed.sidebarCollapsed === 'boolean'
          ? parsed.sidebarCollapsed
          : defaults.sidebarCollapsed,
      inspectorOpen:
        typeof parsed.inspectorOpen === 'boolean'
          ? parsed.inspectorOpen
          : defaults.inspectorOpen,
      inspectorWidth:
        typeof parsed.inspectorWidth === 'number' && Number.isFinite(parsed.inspectorWidth)
          ? clampInspectorWidth(parsed.inspectorWidth)
          : defaults.inspectorWidth,
      includeCommunitySafeToClean:
        typeof parsed.includeCommunitySafeToClean === 'boolean'
          ? parsed.includeCommunitySafeToClean
          : defaults.includeCommunitySafeToClean,
    };
  } catch {
    return defaults;
  }
}

function savePersistedPrefs(prefs: PersistedPrefs) {
  if (typeof window === 'undefined') return;
  try {
    window.localStorage.setItem(PREFS_STORAGE_KEY, JSON.stringify(prefs));
  } catch {
    // Ignore storage quota or private-mode failures cleanly
  }
}

function extractPrefs(s: AppStoreState, patch?: Partial<PersistedPrefs>): PersistedPrefs {
  return {
    lang: patch?.lang ?? s.lang,
    theme: patch?.theme ?? s.theme,
    reducedEffects: patch?.reducedEffects ?? s.reducedEffects,
    sidebarCollapsed: patch?.sidebarCollapsed ?? s.sidebarCollapsed,
    inspectorOpen: patch?.inspectorOpen ?? s.inspectorOpen,
    inspectorWidth: patch?.inspectorWidth ?? s.inspectorWidth,
    includeCommunitySafeToClean:
      patch?.includeCommunitySafeToClean ?? s.includeCommunitySafeToClean,
  };
}

const INITIAL_PREFS = loadPersistedPrefs();

let toastCounter = 1;

function recomputeCounts(rows: PackageRowDto[]): CountsDto {
  const c: CountsDto = { ...EMPTY_COUNTS, total: rows.length };
  for (const r of rows) {
    if (r.origin === 'user') c.user += 1;
    else if (r.origin === 'system') c.system += 1;
    else c.updatedSystem += 1;

    if (r.state === 'enabled') c.enabled += 1;
    else if (r.state === 'disabled') c.disabled += 1;
    else c.uninstalledForUser += 1;
  }
  return c;
}

export interface AppStoreState {
  // Preferences
  lang: Language;
  theme: ThemeMode;
  reducedEffects: boolean;
  windowFocused: boolean;
  windowMaximized: boolean;
  activeTab: NavTab;
  activeUtilitySheet: UtilitySheet;
  safetyMode: SafetyMode;
  includeCommunitySafeToClean: boolean;

  // Device & ADB
  serverInfo: ServerInfoDto | null;
  devices: DeviceDto[];
  unauthorizedSerials: string[];
  activeDevice: DeviceDto | null;
  users: UserDto[];
  activeUserId: number | null;
  activeViewGen: number;
  activeSessionGen: number;
  unresolvedJournalCount: number;

  // Packages
  rows: PackageRowDto[];
  counts: CountsDto;
  dynamicProtections: DynamicProtectionDto | null;
  coverage: CoverageDto;
  loadingPackages: boolean;

  // Filters & Sort
  searchQuery: string;
  categoryFilter: CategoryFilter;
  originFilter: OriginFilter;
  statusFilter: StatusFilter;
  tierFilters: Record<ClassificationTier, boolean>;
  sortCol: SortColumn;
  sortAsc: boolean;

  // Selection, Inspector & Icons
  selectedPackages: Record<string, true>;
  focusedPackage: string | null;
  sidebarCollapsed: boolean;
  inspectorOpen: boolean;
  inspectorWidth: number;
  systemTool: SystemToolId;
  settingsSection: SettingsSectionId;
  detailsCache: Record<string, PackageDetailsDto>;
  detailsErrors: Record<string, string>;
  inspectingPackages: Record<string, true>;
  iconStates: Record<string, IconState>;

  // Modals & Progress
  dryRunLoading: boolean;
  pendingDryRunItems: ActionItemInput[] | null;
  dryRunReport: DryRunReportDto | null;
  batchProgress: BatchProgressUi;
  apkInstall: ApkInstallStatusDto;
  apkInstallCancelRequested: boolean;
  activeTask: ActiveTaskDto | null;

  // Recovery & Catalogs
  historyOperations: HistoryOperationDto[];
  activeUndoProposal: UndoProposalDto | null;
  installedCatalogs: CatalogInfoDto[];
  catalogUpdating: boolean;
  uadBannerDismissed: boolean;

  // System, Smart Doctor, Live Ad Trap, OTA Guard & QR Pairing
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

  // Toasts
  toasts: ToastItem[];

  // UI Actions
  setLang: (lang: Language) => void;
  setTheme: (theme: ThemeMode) => void;
  setWindowFocused: (v: boolean) => void;
  setWindowMaximized: (v: boolean) => void;
  setActiveTab: (tab: NavTab) => void;
  setActiveUtilitySheet: (sheet: UtilitySheet) => void;
  setSafetyMode: (mode: SafetyMode) => void;
  setIncludeCommunitySafeToClean: (v: boolean) => void;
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
  setSidebarCollapsed: (v: boolean) => void;
  setInspectorOpen: (v: boolean) => void;
  setInspectorWidth: (w: number) => void;
  setSystemTool: (tool: SystemToolId) => void;
  setSettingsSection: (sec: SettingsSectionId) => void;
  markInspecting: (pid: string) => void;
  clearDetailsError: (pid: string) => void;
  clearIconStateFor: (pid: string) => void;
  setDryRunLoading: (v: boolean) => void;
  setPendingDryRunItems: (items: ActionItemInput[] | null) => void;
  setDryRunReport: (r: DryRunReportDto | null) => void;
  setCancelRequested: (v: boolean) => void;
  setApkInstallCancelRequested: (v: boolean) => void;
  setUadBannerDismissed: (v: boolean) => void;
  setActiveUndoProposal: (u: UndoProposalDto | null) => void;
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
  pushToast: (notice: NoticeDto) => void;
  dismissToast: (id: number) => void;

  // Backend Event Reducers (strict viewGen stale-event filtering!)
  onServerReady: (info: ServerInfoDto) => void;
  onDevicesUpdated: (d: DevicesUpdatedDto) => void;
  onDeviceDisconnected: () => void;
  onDeviceSelected: (d: DeviceSelectedDto) => void;
  onPackagesLoaded: (p: PackagesLoadedDto) => void;
  onPackagesReclassified: (p: { viewGen: number; rows: PackageRowDto[]; coverage: CoverageDto }) => void;
  onPackageDelta: (d: PackageDeltaDto) => void;
  onPackageStopped: (p: PackageStoppedDto) => void;
  onPackageDetails: (d: { viewGen: number; details: PackageDetailsDto }) => void;
  onPackageDetailsError: (d: PackageDetailsErrorDto) => void;
  onIconEvent: (e: IconEventDto) => void;
  onIconCacheCleared: () => void;
  onBatchProgress: (p: BatchProgressDto) => void;
  onBatchFinished: (f: BatchFinishedDto) => void;
  onApkInstall: (s: ApkInstallStatusDto) => void;
  onTaskBusy: (t: ActiveTaskDto) => void;
  onHistoryLoaded: (h: HistoryLoadedDto) => void;
  onJournalReconciled: (payload?: { unresolvedCount?: number }) => void;
  onCatalogStatus: (c: { installedCatalogs: CatalogInfoDto[]; updating: boolean }) => void;
  onAdTrapEvent: (e: AdTrapEventDto) => void;
  onOtaDrift: (d: OtaDriftDto) => void;
  onQrPairingStatus: (s: QrPairingStatusDto) => void;
}

const DEFAULT_TIER_FILTERS = Object.fromEntries(ALL_TIERS.map((t) => [t, true])) as Record<
  ClassificationTier,
  boolean
>;

/** Produces a clean initial data snapshot (used by store init and test isolation). */
export function createInitialStoreState(overrides?: Partial<PersistedPrefs>) {
  return {
    lang: overrides?.lang ?? INITIAL_PREFS.lang,
    theme: overrides?.theme ?? INITIAL_PREFS.theme,
    reducedEffects: overrides?.reducedEffects ?? INITIAL_PREFS.reducedEffects,
    windowFocused: true,
    windowMaximized: false,
    activeTab: 'apps' as NavTab,
    activeUtilitySheet: null as UtilitySheet,
    safetyMode: 'safe' as SafetyMode,
    includeCommunitySafeToClean:
      overrides?.includeCommunitySafeToClean ?? INITIAL_PREFS.includeCommunitySafeToClean,

    serverInfo: null as ServerInfoDto | null,
    devices: [] as DeviceDto[],
    unauthorizedSerials: [] as string[],
    activeDevice: null as DeviceDto | null,
    users: [] as UserDto[],
    activeUserId: null as number | null,
    activeViewGen: 0,
    activeSessionGen: 0,
    unresolvedJournalCount: 0,

    rows: [] as PackageRowDto[],
    counts: { ...EMPTY_COUNTS },
    dynamicProtections: null as DynamicProtectionDto | null,
    coverage: { ...EMPTY_COVERAGE },
    loadingPackages: false,

    searchQuery: '',
    categoryFilter: 'all' as CategoryFilter,
    originFilter: 'all' as OriginFilter,
    statusFilter: 'all' as StatusFilter,
    tierFilters: { ...DEFAULT_TIER_FILTERS },
    sortCol: 'packageId' as SortColumn,
    sortAsc: true,

    selectedPackages: {} as Record<string, true>,
    focusedPackage: null as string | null,
    sidebarCollapsed: overrides?.sidebarCollapsed ?? INITIAL_PREFS.sidebarCollapsed,
    inspectorOpen: overrides?.inspectorOpen ?? INITIAL_PREFS.inspectorOpen,
    inspectorWidth: overrides?.inspectorWidth ?? INITIAL_PREFS.inspectorWidth,
    systemTool: 'lag' as SystemToolId,
    settingsSection: 'general' as SettingsSectionId,
    detailsCache: {} as Record<string, PackageDetailsDto>,
    detailsErrors: {} as Record<string, string>,
    inspectingPackages: {} as Record<string, true>,
    iconStates: {} as Record<string, IconState>,

    dryRunLoading: false,
    pendingDryRunItems: null as ActionItemInput[] | null,
    dryRunReport: null as DryRunReportDto | null,
    batchProgress: { ...EMPTY_BATCH },
    apkInstall: {
      running: false,
      label: null,
      splitCount: 0,
      outcome: null,
      detail: null,
    } as ApkInstallStatusDto,
    apkInstallCancelRequested: false,
    activeTask: null as ActiveTaskDto | null,

    historyOperations: [] as HistoryOperationDto[],
    activeUndoProposal: null as UndoProposalDto | null,
    installedCatalogs: [] as CatalogInfoDto[],
    catalogUpdating: false,
    uadBannerDismissed: false,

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

    toasts: [] as ToastItem[],
  };
}

export const useAppStore = create<AppStoreState>((set) => ({
  ...createInitialStoreState(),

  setLang: (lang) =>
    set((s) => {
      savePersistedPrefs(extractPrefs(s, { lang }));
      return { lang };
    }),
  setTheme: (theme) =>
    set((s) => {
      savePersistedPrefs(extractPrefs(s, { theme }));
      return { theme };
    }),
  setWindowFocused: (windowFocused) => set({ windowFocused }),
  setWindowMaximized: (windowMaximized) => set({ windowMaximized }),
  setActiveTab: (activeTab) => set({ activeTab }),
  setActiveUtilitySheet: (activeUtilitySheet) => set({ activeUtilitySheet }),
  setSafetyMode: (safetyMode) => set({ safetyMode }),
  setIncludeCommunitySafeToClean: (includeCommunitySafeToClean) =>
    set((s) => {
      savePersistedPrefs(extractPrefs(s, { includeCommunitySafeToClean }));
      return { includeCommunitySafeToClean };
    }),
  setLoadingPackages: (loadingPackages) => set({ loadingPackages }),
  setSearchQuery: (searchQuery) => set({ searchQuery }),
  setCategoryFilter: (categoryFilter) => set({ categoryFilter }),
  setOriginFilter: (originFilter) => set({ originFilter }),
  setStatusFilter: (statusFilter) => set({ statusFilter }),
  toggleTierFilter: (tier) =>
    set((s) => ({
      tierFilters: { ...s.tierFilters, [tier]: !s.tierFilters[tier] },
      categoryFilter: s.categoryFilter === 'safeToClean' ? 'all' : s.categoryFilter,
    })),
  selectOnlyTier: (tier) =>
    set({
      categoryFilter: 'all',
      originFilter: 'all',
      statusFilter: 'all',
      tierFilters: tier
        ? (Object.fromEntries(ALL_TIERS.map((t) => [t, t === tier])) as Record<
            ClassificationTier,
            boolean
          >)
        : { ...DEFAULT_TIER_FILTERS },
    }),
  resetFilters: () =>
    set({
      originFilter: 'all',
      statusFilter: 'all',
      tierFilters: { ...DEFAULT_TIER_FILTERS },
    }),
  toggleSort: (col) =>
    set((s) =>
      s.sortCol === col ? { sortAsc: !s.sortAsc } : { sortCol: col, sortAsc: true },
    ),
  toggleSelectPackage: (pid) =>
    set((s) => {
      const row = s.rows.find((r) => r.packageId === pid);
      if (row?.safetyLocked) return s;
      const next = { ...s.selectedPackages };
      if (next[pid]) delete next[pid];
      else next[pid] = true;
      return { selectedPackages: next };
    }),
  selectVisibleEligible: (visibleIds) =>
    set((s) => {
      const rowById = new Map(s.rows.map((r) => [r.packageId, r]));
      const next = { ...s.selectedPackages };
      for (const id of visibleIds) {
        const row = rowById.get(id);
        if (!row || row.safetyLocked || row.tier === 'unsafe') {
          continue;
        }
        next[id] = true;
      }
      return { selectedPackages: next };
    }),
  selectAllSafeRecommended: (visibleIds) =>
    set((s) => {
      const rowById = new Map(s.rows.map((r) => [r.packageId, r]));
      const next = { ...s.selectedPackages };
      for (const id of visibleIds) {
        const row = rowById.get(id);
        if (!row || !isEligibleSafeToClean(row, s.includeCommunitySafeToClean)) {
          continue;
        }
        next[id] = true;
      }
      return { selectedPackages: next };
    }),
  clearSelection: () => set({ selectedPackages: {} }),
  setFocusedPackage: (focusedPackage, openInspector) =>
    set((s) => {
      const nextOpen = openInspector !== undefined ? openInspector : s.inspectorOpen;
      if (nextOpen !== s.inspectorOpen) {
        savePersistedPrefs(extractPrefs(s, { inspectorOpen: nextOpen }));
      }
      return { focusedPackage, inspectorOpen: nextOpen };
    }),
  setSidebarCollapsed: (sidebarCollapsed) =>
    set((s) => {
      savePersistedPrefs(extractPrefs(s, { sidebarCollapsed }));
      return { sidebarCollapsed };
    }),
  setInspectorOpen: (inspectorOpen) =>
    set((s) => {
      savePersistedPrefs(extractPrefs(s, { inspectorOpen }));
      return { inspectorOpen };
    }),
  setInspectorWidth: (w) =>
    set((s) => {
      const inspectorWidth = clampInspectorWidth(w);
      savePersistedPrefs(extractPrefs(s, { inspectorWidth }));
      return { inspectorWidth };
    }),
  setSystemTool: (systemTool) => set({ systemTool }),
  setSettingsSection: (settingsSection) => set({ settingsSection }),
  markInspecting: (pid) =>
    set((s) => {
      const nextErr = { ...s.detailsErrors };
      delete nextErr[pid];
      return {
        detailsErrors: nextErr,
        inspectingPackages: { ...s.inspectingPackages, [pid]: true },
      };
    }),
  clearDetailsError: (pid) =>
    set((s) => {
      const nextErr = { ...s.detailsErrors };
      delete nextErr[pid];
      return { detailsErrors: nextErr };
    }),
  clearIconStateFor: (pid) =>
    set((s) => {
      const next = { ...s.iconStates };
      delete next[pid];
      return { iconStates: next };
    }),
  setDryRunLoading: (dryRunLoading) => set({ dryRunLoading }),
  setPendingDryRunItems: (pendingDryRunItems) => set({ pendingDryRunItems }),
  setDryRunReport: (dryRunReport) =>
    set((s) => ({
      dryRunReport,
      activeUtilitySheet: dryRunReport ? null : s.activeUtilitySheet,
      pendingDryRunItems: dryRunReport ? s.pendingDryRunItems : null,
    })),
  setCancelRequested: (cancelRequested) =>
    set((s) => ({ batchProgress: { ...s.batchProgress, cancelRequested } })),
  setApkInstallCancelRequested: (apkInstallCancelRequested) => set({ apkInstallCancelRequested }),
  setUadBannerDismissed: (uadBannerDismissed) => set({ uadBannerDismissed }),
  setActiveUndoProposal: (activeUndoProposal) => set({ activeUndoProposal }),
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
          id: toastCounter++,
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
  pushToast: (notice) =>
    set((s) => {
      const id = toastCounter++;
      const next = [...s.toasts.slice(-3), { id, ...notice }];
      return { toasts: next };
    }),
  dismissToast: (id) =>
    set((s) => ({ toasts: s.toasts.filter((t) => t.id !== id) })),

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
  onPackagesLoaded: (p) =>
    set((s) => {
      if (p.viewGen < s.activeViewGen) return s;
      const validIds = new Set(p.rows.map((r) => r.packageId));
      const keptSel: Record<string, true> = {};
      for (const k of Object.keys(s.selectedPackages)) {
        if (validIds.has(k)) keptSel[k] = true;
      }
      const nextFocus =
        s.focusedPackage && validIds.has(s.focusedPackage)
          ? s.focusedPackage
          : (p.rows.find((r) => isEligibleSafeToClean(r, s.includeCommunitySafeToClean))
              ?.packageId ??
            p.rows[0]?.packageId ??
            null);
      return {
        activeViewGen: p.viewGen,
        activeUserId: p.userId,
        rows: p.rows,
        counts: p.counts,
        dynamicProtections: p.dynamic,
        coverage: p.coverage,
        loadingPackages: false,
        selectedPackages: keptSel,
        focusedPackage: nextFocus,
      };
    }),
  onPackagesReclassified: (p) =>
    set((s) => {
      if (p.viewGen !== s.activeViewGen) return s;
      return { rows: p.rows, coverage: p.coverage };
    }),
  onPackageDelta: (d) =>
    set((s) => {
      if (d.viewGen !== s.activeViewGen) return s;
      let nextRows: PackageRowDto[];
      const nextSel = { ...s.selectedPackages };
      if (!d.present) {
        nextRows = s.rows.filter((r) => r.packageId !== d.packageId);
        delete nextSel[d.packageId];
      } else {
        nextRows = s.rows.map((r) =>
          r.packageId === d.packageId
            ? {
                ...r,
                origin: d.origin ?? r.origin,
                state: d.state ?? r.state,
              }
            : r,
        );
      }

      const inactiveNow = !d.present || d.state !== 'enabled';

      // Cascade verified state change to Smart Lag Doctor audit so disabled/removed apps disappear immediately
      let nextAudit = s.deviceAudit;
      if (s.deviceAudit && inactiveNow) {
        const bloatRamHogs = s.deviceAudit.bloatRamHogs.filter(
          (i) => i.packageId !== d.packageId,
        );
        const adwareSuspects = s.deviceAudit.adwareSuspects.filter(
          (i) => i.packageId !== d.packageId,
        );
        const backgroundDrainers = s.deviceAudit.backgroundDrainers.filter(
          (i) => i.packageId !== d.packageId,
        );
        const totalReclaimableKb = bloatRamHogs.reduce((acc, item) => acc + item.pssKb, 0);
        nextAudit = {
          ...s.deviceAudit,
          bloatRamHogs,
          adwareSuspects,
          backgroundDrainers,
          totalReclaimableKb,
        };
      }

      // Cascade to Running Processes & Foreground Report (disabled/removed apps stop immediately on Android)
      const nextRunningProcesses = inactiveNow
        ? s.runningProcesses.filter((p) => p.packageId !== d.packageId)
        : s.runningProcesses;

      const nextForegroundReport =
        s.foregroundReport && inactiveNow
          ? {
              focusedPackage:
                s.foregroundReport.focusedPackage === d.packageId
                  ? null
                  : s.foregroundReport.focusedPackage,
              focusedActivity:
                s.foregroundReport.focusedPackage === d.packageId
                  ? null
                  : s.foregroundReport.focusedActivity,
              overlayWindows: s.foregroundReport.overlayWindows.filter(
                (w) => w.packageId !== d.packageId,
              ),
            }
          : s.foregroundReport;

      // Invalidate stale cached Inspector details for mutated package
      let nextDetailsCache = s.detailsCache;
      if (s.detailsCache[d.packageId]) {
        nextDetailsCache = { ...s.detailsCache };
        delete nextDetailsCache[d.packageId];
      }

      return {
        rows: nextRows,
        counts: recomputeCounts(nextRows),
        selectedPackages: nextSel,
        deviceAudit: nextAudit,
        runningProcesses: nextRunningProcesses,
        foregroundReport: nextForegroundReport,
        detailsCache: nextDetailsCache,
        otaDriftItems: s.otaDriftItems.filter(
          (it) => !(it.packageId === d.packageId && inactiveNow),
        ),
      };
    }),
  onPackageStopped: (p) =>
    set((s) => {
      if (p.viewGen !== s.activeViewGen) return s;
      return {
        runningProcesses: s.runningProcesses.filter((proc) => proc.packageId !== p.packageId),
      };
    }),
  onPackageDetails: (d) =>
    set((s) => {
      if (d.viewGen !== s.activeViewGen) return s;
      const nextInsp = { ...s.inspectingPackages };
      delete nextInsp[d.details.packageId];
      const nextErr = { ...s.detailsErrors };
      delete nextErr[d.details.packageId];
      return {
        inspectingPackages: nextInsp,
        detailsErrors: nextErr,
        detailsCache: { ...s.detailsCache, [d.details.packageId]: d.details },
      };
    }),
  onPackageDetailsError: (d) =>
    set((s) => {
      if (d.viewGen !== s.activeViewGen) return s;
      const nextInsp = { ...s.inspectingPackages };
      delete nextInsp[d.packageId];
      return {
        inspectingPackages: nextInsp,
        detailsErrors: { ...s.detailsErrors, [d.packageId]: d.error },
      };
    }),
  onIconEvent: (e) =>
    set((s) => {
      if (e.viewGen !== s.activeViewGen) return s;
      const trimmedLabel = e.appLabel?.trim();
      let nextRows = s.rows;
      if (trimmedLabel) {
        const idx = s.rows.findIndex((r) => r.packageId === e.packageId);
        if (idx >= 0 && s.rows[idx].friendlyName !== trimmedLabel) {
          nextRows = s.rows.slice();
          nextRows[idx] = { ...nextRows[idx], friendlyName: trimmedLabel };
        }
      }
      return {
        rows: nextRows,
        iconStates: {
          ...s.iconStates,
          [e.packageId]: {
            status: e.status,
            cacheKey: e.cacheKey ?? undefined,
            sizeBytes: e.sizeBytes ?? undefined,
          },
        },
      };
    }),
  onIconCacheCleared: () => set({ iconStates: {} }),
  onBatchProgress: (p) =>
    set((s) => ({
      dryRunReport: null,
      batchProgress: {
        running: true,
        preparingSnapshot: p.preparingSnapshot,
        cancelRequested: p.kind === 'preparing' ? false : s.batchProgress.cancelRequested,
        stepIndex: p.stepIndex,
        totalSteps: p.totalSteps,
        completedSteps: p.completedSteps,
        succeeded: p.succeeded,
        failed: p.failed,
        packageId: p.packageId,
        friendlyName: p.friendlyName,
        action: p.action,
      },
    })),
  onBatchFinished: (f) =>
    set((s) => {
      const completedRaw = f.completedItems ?? [];
      const failuresRaw = f.failures ?? [];
      const primaryAction =
        completedRaw[0]?.action ?? s.batchProgress.action ?? 'disable';

      const items: CompletedAppItem[] = [
        ...completedRaw.map((c) => {
          const pssKb = s.auditPssByPkg[c.packageId];
          return {
            packageId: c.packageId,
            friendlyName: c.friendlyName,
            action: c.action,
            detail: pssKb && pssKb >= 1024 ? `~${(pssKb / 1024).toFixed(0)} MB RAM` : undefined,
            status: 'succeeded' as const,
          };
        }),
        ...failuresRaw.map((fail) => ({
          packageId: fail.packageId,
          friendlyName: fail.friendlyName,
          action: primaryAction,
          status: 'failed' as const,
          errorReason: s.lang === 'vi' ? fail.reasonVi : fail.reasonEn,
        })),
      ];

      const reclaimedEstKb = completedRaw.reduce(
        (sum, c) =>
          c.action === 'disable' || c.action === 'remove' || c.action === 'removeKeepData'
            ? sum + (s.auditPssByPkg[c.packageId] ?? 0)
            : sum,
        0,
      );

      const actionTitlePair = (act: string, count: number): [string, string] => {
        switch (act) {
          case 'disable':
            return [
              `Disabled ${count} app${count === 1 ? '' : 's'} successfully`,
              `Đã tắt thành công ${count} ứng dụng`,
            ];
          case 'remove':
          case 'removeKeepData':
            return [
              `Removed ${count} app${count === 1 ? '' : 's'} successfully`,
              `Đã gỡ thành công ${count} ứng dụng`,
            ];
          case 'enable':
            return [
              `Enabled ${count} app${count === 1 ? '' : 's'} successfully`,
              `Đã bật lại thành công ${count} ứng dụng`,
            ];
          case 'restore':
            return [
              `Restored ${count} app${count === 1 ? '' : 's'} successfully`,
              `Đã khôi phục thành công ${count} ứng dụng`,
            ];
          case 'resetUpdates':
            return [
              `Reset updates for ${count} app${count === 1 ? '' : 's'}`,
              `Đã gỡ bản cập nhật cho ${count} ứng dụng`,
            ];
          default:
            return [
              `Completed ${count} app${count === 1 ? '' : 's'}`,
              `Đã xử lý thành công ${count} ứng dụng`,
            ];
        }
      };

      const outcome: ActionCompletionState['outcome'] =
        f.status === 'completed'
          ? 'success'
          : f.status === 'cancelled'
            ? 'cancelled'
            : f.succeeded > 0
              ? 'partial'
              : 'error';

      let titleEn: string;
      let titleVi: string;
      let subtitleEn: string | undefined;
      let subtitleVi: string | undefined;

      if (f.status === 'completed') {
        [titleEn, titleVi] = actionTitlePair(primaryAction, f.succeeded);
      } else if (f.status === 'cancelled') {
        titleEn = `Stopped after ${f.succeeded} of ${f.total} app(s)`;
        titleVi = `Đã dừng sau ${f.succeeded}/${f.total} ứng dụng`;
        subtitleEn = `${Math.max(0, f.total - f.succeeded)} remaining app(s) were skipped safely.`;
        subtitleVi = `Đã bỏ qua an toàn ${Math.max(0, f.total - f.succeeded)} ứng dụng còn lại.`;
      } else if (f.status === 'partialFailure') {
        titleEn = `${f.succeeded} succeeded, ${f.failed} failed`;
        titleVi = `Hoàn tất một phần: ${f.succeeded} thành công, ${f.failed} lỗi`;
      } else {
        titleEn = `Interrupted after ${f.succeeded}/${f.total} app(s)`;
        titleVi = `Bị gián đoạn sau ${f.succeeded}/${f.total} ứng dụng`;
        subtitleEn = 'Open Recovery & Undo to verify device state.';
        subtitleVi = 'Mở Khôi phục & Hoàn tác để đối chiếu trạng thái máy.';
      }

      const canUndo =
        f.succeeded > 0 &&
        Boolean(f.opId) &&
        (primaryAction === 'disable' ||
          primaryAction === 'enable' ||
          primaryAction === 'remove' ||
          primaryAction === 'restore');

      const actionCompletion: ActionCompletionState = {
        id: toastCounter++,
        kind: 'batch',
        outcome,
        primaryAction,
        titleEn,
        titleVi,
        subtitleEn,
        subtitleVi,
        reclaimedEstKb: reclaimedEstKb >= 1024 ? reclaimedEstKb : undefined,
        items,
        opId: f.opId,
        canUndo,
        canRecheckAudit: Boolean(s.deviceAudit) && f.succeeded > 0,
      };

      return {
        batchProgress: { ...EMPTY_BATCH },
        selectedPackages: {},
        activeUndoProposal: null,
        actionCompletion,
        unresolvedJournalCount:
          typeof f.unresolvedJournalCount === 'number'
            ? f.unresolvedJournalCount
            : s.unresolvedJournalCount,
      };
    }),
  onApkInstall: (apkInstall) =>
    set((s) => {
      if (!apkInstall.running && apkInstall.outcome) {
        const lbl = apkInstall.label ?? 'APK';
        if (apkInstall.outcome === 'succeeded') {
          const splitNoteEn =
            apkInstall.splitCount > 1 ? `${apkInstall.splitCount} split files installed` : undefined;
          const splitNoteVi =
            apkInstall.splitCount > 1 ? `Đã cài gói chia nhỏ (${apkInstall.splitCount} tệp)` : undefined;
          return {
            apkInstall,
            apkInstallCancelRequested: false,
            actionCompletion: {
              id: toastCounter++,
              kind: 'apkInstall',
              outcome: 'success',
              primaryAction: 'installApk',
              titleEn: 'APK Installed Successfully',
              titleVi: 'Cài đặt APK thành công',
              subtitleEn: splitNoteEn,
              subtitleVi: splitNoteVi,
              items: [
                {
                  packageId: lbl,
                  friendlyName: lbl,
                  action: 'installApk',
                  status: 'succeeded',
                },
              ],
            },
          };
        }
        const id = toastCounter++;
        const notice: NoticeDto =
          apkInstall.outcome === 'cancelled'
            ? {
                level: 'info',
                en: `Cancelled installing ${lbl}.`,
                vi: `Đã hủy cài đặt ${lbl}.`,
              }
            : {
                level: 'error',
                en: `Install ${lbl}: ${apkInstall.detail ?? apkInstall.outcome}`,
                vi: `Cài đặt ${lbl}: ${apkInstall.detail ?? apkInstall.outcome}`,
              };
        return {
          apkInstall,
          apkInstallCancelRequested: false,
          toasts: [...s.toasts.slice(-3), { id, ...notice }],
        };
      }
      return {
        apkInstall,
        apkInstallCancelRequested: apkInstall.running ? false : s.apkInstallCancelRequested,
      };
    }),
  onTaskBusy: (task) =>
    set((s) => ({
      activeTask: task.busy ? task : s.activeTask?.kind === task.kind ? null : s.activeTask,
    })),
  onHistoryLoaded: (h) => set({ historyOperations: h.operations }),
  onJournalReconciled: (payload) =>
    set({ unresolvedJournalCount: payload?.unresolvedCount ?? 0 }),
  onCatalogStatus: (c) =>
    set({ installedCatalogs: c.installedCatalogs, catalogUpdating: c.updating }),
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
}));
