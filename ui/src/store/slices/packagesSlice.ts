import { isEligibleSafeToClean } from '../../lib/i18n';
import type {
  CategoryFilter,
  ClassificationTier,
  CountsDto,
  DynamicProtectionDto,
  IconEventDto,
  OriginFilter,
  PackageDetailsDto,
  PackageRowDto,
  SortColumn,
  StatusFilter,
} from '../../types/ipc';
import { extractPrefs, savePersistedPrefs } from '../persistence';
import {
  ALL_TIERS,
  DEFAULT_TIER_FILTERS,
  EMPTY_COUNTS,
  EMPTY_COVERAGE,
  type AppSliceCreator,
  type AppStoreState,
  type IconState,
  type PackagesSlice,
} from '../types';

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

function applyIconEventsBatch(
  s: AppStoreState,
  events: IconEventDto[],
): AppStoreState | Partial<AppStoreState> {
  if (events.length === 0) return s;
  let nextIconStates: Record<string, IconState> | null = null;
  let rowIndexMap: Map<string, number> | null = null;
  let nextRows: PackageRowDto[] | null = null;

  for (const e of events) {
    if (e.viewGen !== s.activeViewGen) continue;
    const prevIcon = (nextIconStates ?? s.iconStates)[e.packageId];
    const nextCacheKey = e.cacheKey ?? undefined;
    const nextSizeBytes = e.sizeBytes ?? undefined;
    if (
      !prevIcon ||
      prevIcon.status !== e.status ||
      prevIcon.cacheKey !== nextCacheKey ||
      prevIcon.sizeBytes !== nextSizeBytes
    ) {
      if (!nextIconStates) nextIconStates = { ...s.iconStates };
      nextIconStates[e.packageId] = {
        status: e.status,
        cacheKey: nextCacheKey,
        sizeBytes: nextSizeBytes,
      };
    }

    const trimmedLabel = e.appLabel?.trim();
    if (trimmedLabel) {
      if (!rowIndexMap) {
        rowIndexMap = new Map<string, number>();
        for (let i = 0; i < s.rows.length; i++) {
          rowIndexMap.set(s.rows[i].packageId, i);
        }
      }
      const idx = rowIndexMap.get(e.packageId);
      if (idx !== undefined) {
        const curRow = (nextRows ?? s.rows)[idx];
        if (curRow.friendlyName !== trimmedLabel) {
          if (!nextRows) nextRows = s.rows.slice();
          nextRows[idx] = { ...curRow, friendlyName: trimmedLabel };
        }
      }
    }
  }

  if (!nextIconStates && !nextRows) return s;
  return {
    rows: nextRows ?? s.rows,
    iconStates: nextIconStates ?? s.iconStates,
  };
}

export function initialPackagesState() {
  return {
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
    detailsCache: {} as Record<string, PackageDetailsDto>,
    detailsErrors: {} as Record<string, string>,
    inspectingPackages: {} as Record<string, true>,
    iconStates: {} as Record<string, IconState>,
  };
}

export const createPackagesSlice: AppSliceCreator<PackagesSlice> = (set) => ({
  ...initialPackagesState(),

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
  onIconEvent: (e) => set((s) => applyIconEventsBatch(s, [e])),
  onIconEventsBatch: (events) => set((s) => applyIconEventsBatch(s, events)),
  onIconCacheCleared: () => set({ iconStates: {} }),
});
