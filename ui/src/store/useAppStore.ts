import { create } from 'zustand';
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
  CuratedProfileSummaryDto,
  DeviceDto,
  DeviceSelectedDto,
  DevicesUpdatedDto,
  DryRunReportDto,
  DynamicProtectionDto,
  HistoryLoadedDto,
  HistoryOperationDto,
  IconEventDto,
  Language,
  NavTab,
  NoticeDto,
  PackageDeltaDto,
  PackageDetailsDto,
  PackageDetailsErrorDto,
  PackageRowDto,
  PackagesLoadedDto,
  ProfileEvalDto,
  RiskSignalsDto,
  SafetyMode,
  ServerInfoDto,
  SnapshotDiffDto,
  SnapshotDto,
  SortColumn,
  StorageOverviewDto,
  ThemeMode,
  UndoProposalDto,
  UpdateCheckResultDto,
  UserDto,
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

interface PersistedPrefs {
  lang: Language;
  theme: ThemeMode;
  reducedEffects: boolean;
}

function loadPersistedPrefs(): PersistedPrefs {
  const defaults: PersistedPrefs = {
    lang: 'en',
    theme: 'system',
    reducedEffects: false,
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
  safetyMode: SafetyMode;
  downgradeSystemUninstallInSafe: boolean;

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
  lastScanMs: number | null;
  lastScanRoundTrips: number | null;
  loadingPackages: boolean;

  // Filters & Sort
  searchQuery: string;
  categoryFilter: CategoryFilter;
  tierFilters: Record<ClassificationTier, boolean>;
  showAdvancedFilters: boolean;
  sortCol: SortColumn;
  sortAsc: boolean;

  // Selection, Inspector & Icons
  selectedPackages: Record<string, true>;
  focusedPackage: string | null;
  inspectorOpen: boolean;
  detailsCache: Record<string, PackageDetailsDto>;
  detailsErrors: Record<string, string>;
  inspectingPackages: Record<string, true>;
  iconStates: Record<string, IconState>;

  // Modals & Progress
  dryRunLoading: boolean;
  pendingDryRunItems: ActionItemInput[] | null;
  dryRunReport: DryRunReportDto | null;
  batchProgress: BatchProgressUi;
  pendingApkInstallPaths: string[] | null;
  apkInstall: ApkInstallStatusDto;
  apkInstallCancelRequested: boolean;
  activeTask: ActiveTaskDto | null;

  // Recovery, Profiles, Catalogs
  snapshots: SnapshotDto[];
  historyOperations: HistoryOperationDto[];
  activeSnapshotDiff: SnapshotDiffDto | null;
  activeUndoProposal: UndoProposalDto | null;
  activeProfileEval: ProfileEvalDto | null;
  installedCatalogs: CatalogInfoDto[];
  catalogUpdating: boolean;
  uadBannerDismissed: boolean;

  // Phase 1-6 Metadata, Privacy, Curated Profiles & Controls
  storageOverview: StorageOverviewDto | null;
  loadingStorage: boolean;
  riskSignals: RiskSignalsDto | null;
  curatedProfiles: CuratedProfileSummaryDto[];
  controlPlanPreview: ControlPlanPreviewDto | null;
  updateCheckResult: UpdateCheckResultDto | null;
  showStorageColumn: boolean;
  showCacheColumn: boolean;
  showVersionColumn: boolean;
  showInstallerColumn: boolean;

  // Toasts
  toasts: ToastItem[];

  // UI Actions
  setLang: (lang: Language) => void;
  setTheme: (theme: ThemeMode) => void;
  setReducedEffects: (v: boolean) => void;
  setWindowFocused: (v: boolean) => void;
  setWindowMaximized: (v: boolean) => void;
  setActiveTab: (tab: NavTab) => void;
  setSafetyMode: (mode: SafetyMode) => void;
  setDowngradeInSafe: (v: boolean) => void;
  setLoadingPackages: (v: boolean) => void;
  setSearchQuery: (q: string) => void;
  setCategoryFilter: (f: CategoryFilter) => void;
  toggleTierFilter: (tier: ClassificationTier) => void;
  setShowAdvancedFilters: (v: boolean) => void;
  toggleSort: (col: SortColumn) => void;
  toggleSelectPackage: (pid: string) => void;
  selectAllSafeRecommended: (visibleIds: string[]) => void;
  clearSelection: () => void;
  setFocusedPackage: (pid: string | null, openInspector?: boolean) => void;
  setInspectorOpen: (v: boolean) => void;
  markInspecting: (pid: string) => void;
  clearDetailsError: (pid: string) => void;
  clearIconStateFor: (pid: string) => void;
  setDryRunLoading: (v: boolean) => void;
  setPendingDryRunItems: (items: ActionItemInput[] | null) => void;
  setDryRunReport: (r: DryRunReportDto | null) => void;
  setCancelRequested: (v: boolean) => void;
  setPendingApkInstallPaths: (paths: string[] | null) => void;
  setApkInstallCancelRequested: (v: boolean) => void;
  setUadBannerDismissed: (v: boolean) => void;
  setActiveSnapshotDiff: (d: SnapshotDiffDto | null) => void;
  setActiveUndoProposal: (u: UndoProposalDto | null) => void;
  setActiveProfileEval: (p: ProfileEvalDto | null) => void;
  setStorageOverview: (ov: StorageOverviewDto | null) => void;
  setLoadingStorage: (v: boolean) => void;
  setRiskSignals: (sig: RiskSignalsDto | null) => void;
  setCuratedProfiles: (list: CuratedProfileSummaryDto[]) => void;
  setControlPlanPreview: (plan: ControlPlanPreviewDto | null) => void;
  setUpdateCheckResult: (res: UpdateCheckResultDto | null) => void;
  toggleColumnVisibility: (col: 'storage' | 'cache' | 'version' | 'installer') => void;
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
    safetyMode: 'safe' as SafetyMode,
    downgradeSystemUninstallInSafe: true,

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
    lastScanMs: null as number | null,
    lastScanRoundTrips: null as number | null,
    loadingPackages: false,

    searchQuery: '',
    categoryFilter: 'all' as CategoryFilter,
    tierFilters: { ...DEFAULT_TIER_FILTERS },
    showAdvancedFilters: false,
    sortCol: 'packageId' as SortColumn,
    sortAsc: true,

    selectedPackages: {} as Record<string, true>,
    focusedPackage: null as string | null,
    inspectorOpen: true,
    detailsCache: {} as Record<string, PackageDetailsDto>,
    detailsErrors: {} as Record<string, string>,
    inspectingPackages: {} as Record<string, true>,
    iconStates: {} as Record<string, IconState>,

    dryRunLoading: false,
    pendingDryRunItems: null as ActionItemInput[] | null,
    dryRunReport: null as DryRunReportDto | null,
    batchProgress: { ...EMPTY_BATCH },
    pendingApkInstallPaths: null as string[] | null,
    apkInstall: {
      running: false,
      label: null,
      splitCount: 0,
      outcome: null,
      detail: null,
    } as ApkInstallStatusDto,
    apkInstallCancelRequested: false,
    activeTask: null as ActiveTaskDto | null,

    snapshots: [] as SnapshotDto[],
    historyOperations: [] as HistoryOperationDto[],
    activeSnapshotDiff: null as SnapshotDiffDto | null,
    activeUndoProposal: null as UndoProposalDto | null,
    activeProfileEval: null as ProfileEvalDto | null,
    installedCatalogs: [] as CatalogInfoDto[],
    catalogUpdating: false,
    uadBannerDismissed: false,
    storageOverview: null as StorageOverviewDto | null,
    loadingStorage: false,
    riskSignals: null as RiskSignalsDto | null,
    curatedProfiles: [] as CuratedProfileSummaryDto[],
    controlPlanPreview: null as ControlPlanPreviewDto | null,
    updateCheckResult: null as UpdateCheckResultDto | null,
    showStorageColumn: false,
    showCacheColumn: false,
    showVersionColumn: false,
    showInstallerColumn: false,

    toasts: [] as ToastItem[],
  };
}

export const useAppStore = create<AppStoreState>((set) => ({
  ...createInitialStoreState(),

  setLang: (lang) =>
    set((s) => {
      savePersistedPrefs({ lang, theme: s.theme, reducedEffects: s.reducedEffects });
      return { lang };
    }),
  setTheme: (theme) =>
    set((s) => {
      savePersistedPrefs({ lang: s.lang, theme, reducedEffects: s.reducedEffects });
      return { theme };
    }),
  setReducedEffects: (reducedEffects) =>
    set((s) => {
      savePersistedPrefs({ lang: s.lang, theme: s.theme, reducedEffects });
      return { reducedEffects };
    }),
  setWindowFocused: (windowFocused) => set({ windowFocused }),
  setWindowMaximized: (windowMaximized) => set({ windowMaximized }),
  setActiveTab: (activeTab) => set({ activeTab }),
  setSafetyMode: (safetyMode) => set({ safetyMode }),
  setDowngradeInSafe: (downgradeSystemUninstallInSafe) => set({ downgradeSystemUninstallInSafe }),
  setLoadingPackages: (loadingPackages) => set({ loadingPackages }),
  setSearchQuery: (searchQuery) => set({ searchQuery }),
  setCategoryFilter: (categoryFilter) => set({ categoryFilter }),
  toggleTierFilter: (tier) =>
    set((s) => ({
      tierFilters: { ...s.tierFilters, [tier]: !s.tierFilters[tier] },
      categoryFilter: s.categoryFilter === 'safeToClean' ? 'all' : s.categoryFilter,
    })),
  setShowAdvancedFilters: (showAdvancedFilters) => set({ showAdvancedFilters }),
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
      const next = { ...s.selectedPackages };
      for (const id of visibleIds) next[id] = true;
      return { selectedPackages: next };
    }),
  clearSelection: () => set({ selectedPackages: {} }),
  setFocusedPackage: (focusedPackage, openInspector) =>
    set((s) => ({
      focusedPackage,
      inspectorOpen: openInspector !== undefined ? openInspector : s.inspectorOpen,
    })),
  setInspectorOpen: (inspectorOpen) => set({ inspectorOpen }),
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
      pendingDryRunItems: dryRunReport ? s.pendingDryRunItems : null,
    })),
  setCancelRequested: (cancelRequested) =>
    set((s) => ({ batchProgress: { ...s.batchProgress, cancelRequested } })),
  setPendingApkInstallPaths: (pendingApkInstallPaths) => set({ pendingApkInstallPaths }),
  setApkInstallCancelRequested: (apkInstallCancelRequested) => set({ apkInstallCancelRequested }),
  setUadBannerDismissed: (uadBannerDismissed) => set({ uadBannerDismissed }),
  setActiveSnapshotDiff: (activeSnapshotDiff) => set({ activeSnapshotDiff }),
  setActiveUndoProposal: (activeUndoProposal) => set({ activeUndoProposal }),
  setActiveProfileEval: (activeProfileEval) => set({ activeProfileEval }),
  setStorageOverview: (storageOverview) => set({ storageOverview }),
  setLoadingStorage: (loadingStorage) => set({ loadingStorage }),
  setRiskSignals: (riskSignals) => set({ riskSignals }),
  setCuratedProfiles: (curatedProfiles) => set({ curatedProfiles }),
  setControlPlanPreview: (controlPlanPreview) => set({ controlPlanPreview }),
  setUpdateCheckResult: (updateCheckResult) => set({ updateCheckResult }),
  toggleColumnVisibility: (col) =>
    set((s) => {
      if (col === 'storage') return { showStorageColumn: !s.showStorageColumn };
      if (col === 'cache') return { showCacheColumn: !s.showCacheColumn };
      if (col === 'version') return { showVersionColumn: !s.showVersionColumn };
      return { showInstallerColumn: !s.showInstallerColumn };
    }),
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
      pendingApkInstallPaths: null,
      loadingPackages: false,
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
        storageOverview: null,
        riskSignals: null,
        controlPlanPreview: null,
        pendingDryRunItems: null,
        dryRunReport: null,
        activeSnapshotDiff: null,
        activeUndoProposal: null,
        activeProfileEval: null,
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
          : (p.rows.find((r) => !r.safetyLocked && r.tier === 'recommended')?.packageId ??
            p.rows[0]?.packageId ??
            null);
      return {
        activeViewGen: p.viewGen,
        activeUserId: p.userId,
        rows: p.rows,
        counts: p.counts,
        dynamicProtections: p.dynamic,
        coverage: p.coverage,
        lastScanMs: p.elapsedMs,
        lastScanRoundTrips: p.roundTrips,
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
        notice = {
          level: 'error',
          en: `Finished with notices: ${f.succeeded} succeeded, ${f.failed} failed.`,
          vi: `Hoàn tất một phần: ${f.succeeded} thành công, ${f.failed} lỗi.`,
        };
      } else {
        notice = {
          level: 'error',
          en: `Interrupted after ${f.succeeded}/${f.total} app(s). Check Recovery to sync device.`,
          vi: `Gián đoạn sau ${f.succeeded}/${f.total} ứng dụng. Mở Khôi phục để kiểm tra máy.`,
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
  onHistoryLoaded: (h) =>
    set({ historyOperations: h.operations, snapshots: h.snapshots }),
  onJournalReconciled: (payload) =>
    set({ unresolvedJournalCount: payload?.unresolvedCount ?? 0 }),
  onCatalogStatus: (c) =>
    set({ installedCatalogs: c.installedCatalogs, catalogUpdating: c.updating }),
}));
