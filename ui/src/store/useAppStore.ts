import { create } from 'zustand';
import { isEligibleSafeToClean } from '../lib/i18n';
import type {
  ActionItemInput,
  ActiveTaskDto,
  ApkInstallStatusDto,
  BatchFinishedDto,
  BatchProgressDto,
  CatalogInfoDto,
  CategoryFilter,
  ClassificationTier,
  ControlPlanPreviewDto,
  CountsDto,
  CoverageDto,
  DeviceDto,
  DeviceHealthSnapshotDto,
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
  PackageDeltaDto,
  PackageDetailsDto,
  PackageDetailsErrorDto,
  PackageRowDto,
  PackagesLoadedDto,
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

  // System & Controls
  controlPlanPreview: ControlPlanPreviewDto | null;
  tweakPlanPreview: TweakPlanPreviewDto | null;
  deviceHealth: DeviceHealthSnapshotDto | null;
  foregroundReport: ForegroundOverlayReportDto | null;
  runningProcesses: RunningProcessRamDto[];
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
  resetFilters: () => void;
  toggleSort: (col: SortColumn) => void;
  toggleSelectPackage: (pid: string) => void;
  selectAllSafeRecommended: (visibleIds: string[]) => void;
  clearSelection: () => void;
  setFocusedPackage: (pid: string | null, openInspector?: boolean) => void;
  setSidebarCollapsed: (v: boolean) => void;
  setInspectorOpen: (v: boolean) => void;
  setInspectorWidth: (w: number) => void;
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
  setForegroundReport: (r: ForegroundOverlayReportDto | null) => void;
  setRunningProcesses: (list: RunningProcessRamDto[]) => void;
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
    foregroundReport: null as ForegroundOverlayReportDto | null,
    runningProcesses: [] as RunningProcessRamDto[],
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
  setForegroundReport: (foregroundReport) => set({ foregroundReport }),
  setRunningProcesses: (runningProcesses) => set({ runningProcesses }),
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
      foregroundReport: null,
      runningProcesses: [],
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
        foregroundReport: null,
        runningProcesses: [],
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
      return {
        rows: nextRows,
        counts: recomputeCounts(nextRows),
        selectedPackages: nextSel,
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
      const id = toastCounter++;
      let notice: NoticeDto;
      if (f.status === 'completed') {
        notice = {
          level: 'success',
          en: `Completed ${f.succeeded} of ${f.total} app(s).`,
          vi: `Hoàn tất: đã xử lý ${f.succeeded}/${f.total} ứng dụng.`,
        };
      } else if (f.status === 'cancelled') {
        notice = {
          level: 'info',
          en: `Stopped: ${f.succeeded} completed, ${Math.max(0, f.total - f.succeeded)} skipped.`,
          vi: `Đã dừng: ${f.succeeded} hoàn tất, ${Math.max(0, f.total - f.succeeded)} bỏ qua.`,
        };
      } else if (f.status === 'partialFailure') {
        const failures = f.failures ?? [];
        const first = failures[0];
        if (first && f.succeeded === 0 && failures.length === 1) {
          notice = {
            level: 'error',
            en: `Failed on ${first.friendlyName}: ${first.reasonEn}`,
            vi: `Không thể xử lý ${first.friendlyName}: ${first.reasonVi}`,
          };
        } else if (first) {
          const moreEn = failures.length > 1 ? ` (+${failures.length - 1} more)` : '';
          const moreVi = failures.length > 1 ? ` (+${failures.length - 1} lỗi khác)` : '';
          notice = {
            level: 'error',
            en: `Finished: ${f.succeeded} succeeded, ${f.failed} failed - ${first.friendlyName}: ${first.reasonEn}${moreEn}`,
            vi: `Hoàn tất một phần: ${f.succeeded} thành công, ${f.failed} lỗi - ${first.friendlyName}: ${first.reasonVi}${moreVi}`,
          };
        } else {
          notice = {
            level: 'error',
            en: `Finished with notices: ${f.succeeded} succeeded, ${f.failed} failed.`,
            vi: `Hoàn tất một phần: ${f.succeeded} thành công, ${f.failed} lỗi.`,
          };
        }
      } else {
        const first = f.failures?.[0];
        notice = {
          level: 'error',
          en: first
            ? `Interrupted on ${first.friendlyName}: ${first.reasonEn}`
            : `Interrupted after ${f.succeeded}/${f.total} app(s). Open Recovery to sync device.`,
          vi: first
            ? `Gián đoạn tại ${first.friendlyName}: ${first.reasonVi}`
            : `Gián đoạn sau ${f.succeeded}/${f.total} ứng dụng. Mở Khôi phục để kiểm tra máy.`,
        };
      }
      return {
        batchProgress: { ...EMPTY_BATCH },
        selectedPackages: {},
        unresolvedJournalCount:
          typeof f.unresolvedJournalCount === 'number'
            ? f.unresolvedJournalCount
            : s.unresolvedJournalCount,
        toasts: [...s.toasts.slice(-3), { id, ...notice }],
      };
    }),
  onApkInstall: (apkInstall) =>
    set((s) => {
      if (!apkInstall.running && apkInstall.outcome) {
        const id = toastCounter++;
        const lbl = apkInstall.label ?? 'APK';
        const notice: NoticeDto =
          apkInstall.outcome === 'succeeded'
            ? {
                level: 'success',
                en: `Installed ${lbl} successfully.`,
                vi: `Đã cài đặt ${lbl} thành công.`,
              }
            : apkInstall.outcome === 'cancelled'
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
}));
