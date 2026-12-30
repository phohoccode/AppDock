import {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  type MouseEvent as ReactMouseEvent,
} from 'react';
import {
  Database,
  Download,
  Loader2,
  PanelLeftClose,
  PanelLeftOpen,
  PanelRightClose,
  PanelRightOpen,
  RotateCcw,
  ShieldAlert,
  Smartphone,
  X,
} from 'lucide-react';
import { AnimatePresence, motion } from 'motion/react';
import { desktopApi } from '../api/tauri';
import {
  effectiveFilterTier,
  isCommunityRecommended,
  isEligibleSafeToClean,
  t,
  tierLabel,
  UAD_NG_NOTICE_EN,
  UAD_NG_NOTICE_VI,
} from '../lib/i18n';
import { INSTANT_TRANSITION, SPRING_GENTLE } from '../lib/motion';
import {
  clampInspectorWidth,
  DEFAULT_INSPECTOR_WIDTH,
  useAppStore,
} from '../store/useAppStore';
import type { ActionItemInput, ClassificationTier, PackageRowDto } from '../types/ipc';
import {
  AppleButton,
  AppleCheckbox,
  AppleIconButton,
} from '../components/AppleControls';
import { countActiveFilters, FilterPopover } from '../components/FilterPopover';
import { PackageInspector } from '../components/PackageInspector';
import { PackageTable } from '../components/PackageTable';
import { SelectionBar } from '../components/SelectionBar';

const TIER_RANK: Record<ClassificationTier, number> = {
  recommended: 0,
  optional: 1,
  advanced: 2,
  expert: 3,
  unsafe: 4,
  unknown: 5,
};

const STATE_RANK = {
  enabled: 0,
  disabled: 1,
  uninstalledForUser: 2,
};

const DRAWER_BREAKPOINT_PX = 1040;
const FACET_TIERS: ClassificationTier[] = [
  'optional',
  'advanced',
  'expert',
  'unsafe',
  'unknown',
];

/**
 * Normalizes Vietnamese diacritics (`đ`/`Đ` + NFD combining marks) and punctuation/hyphens
 * so queries like "PC Covid", "pccovid", or "trinh duyet" match "PC-Covid" and "Trình Duyệt".
 */
export function normalizeSearchText(input: string): string {
  return input
    .replace(/[đĐ]/g, 'd')
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, ' ')
    .trim();
}

function compactSearchText(normalized: string): string {
  return normalized.replace(/\s+/g, '');
}

const EMPTY_ICON_STATES: Record<string, { status: string; cacheKey?: string; sizeBytes?: number }> = {};
const EMPTY_DETAILS_CACHE: Record<string, { totalApkSizeBytes?: number | null }> = {};

const ROW_SEARCH_CACHE = new WeakMap<
  PackageRowDto,
  { spaced: string; compact: string; pkgLower: string; nameLower: string }
>();

function getRowSearchEntry(row: PackageRowDto) {
  let entry = ROW_SEARCH_CACHE.get(row);
  if (!entry) {
    const combined = `${row.friendlyName} ${row.packageId} ${row.summaryEn} ${row.summaryVi}`;
    const spaced = normalizeSearchText(combined);
    entry = {
      spaced,
      compact: compactSearchText(spaced),
      pkgLower: row.packageId.toLowerCase(),
      nameLower: row.friendlyName.toLowerCase(),
    };
    ROW_SEARCH_CACHE.set(row, entry);
  }
  return entry;
}

export function AppsPage({
  onRequestDryRun,
}: {
  onRequestDryRun: (items: ActionItemInput[]) => void;
}) {
  const lang = useAppStore((s) => s.lang);
  const activeDevice = useAppStore((s) => s.activeDevice);
  const rows = useAppStore((s) => s.rows);
  const counts = useAppStore((s) => s.counts);
  const loadingPackages = useAppStore((s) => s.loadingPackages);
  const detailsCache = useAppStore((s) =>
    s.sortCol === 'apkSize' ? s.detailsCache : EMPTY_DETAILS_CACHE,
  );
  const iconStates = useAppStore((s) =>
    s.sortCol === 'apkSize' ? s.iconStates : EMPTY_ICON_STATES,
  );
  const searchQuery = useAppStore((s) => s.searchQuery);
  const categoryFilter = useAppStore((s) => s.categoryFilter);
  const setCategoryFilter = useAppStore((s) => s.setCategoryFilter);
  const originFilter = useAppStore((s) => s.originFilter);
  const setOriginFilter = useAppStore((s) => s.setOriginFilter);
  const statusFilter = useAppStore((s) => s.statusFilter);
  const setStatusFilter = useAppStore((s) => s.setStatusFilter);
  const tierFilters = useAppStore((s) => s.tierFilters);
  const selectOnlyTier = useAppStore((s) => s.selectOnlyTier);
  const resetFilters = useAppStore((s) => s.resetFilters);
  const sortCol = useAppStore((s) => s.sortCol);
  const sortAsc = useAppStore((s) => s.sortAsc);
  const sidebarCollapsed = useAppStore((s) => s.sidebarCollapsed);
  const setSidebarCollapsed = useAppStore((s) => s.setSidebarCollapsed);
  const inspectorOpen = useAppStore((s) => s.inspectorOpen);
  const setInspectorOpen = useAppStore((s) => s.setInspectorOpen);
  const inspectorWidth = useAppStore((s) => s.inspectorWidth);
  const setInspectorWidth = useAppStore((s) => s.setInspectorWidth);
  const reduced = useAppStore((s) => s.reducedEffects);
  const coverage = useAppStore((s) => s.coverage);
  const installedCatalogs = useAppStore((s) => s.installedCatalogs);
  const catalogUpdating = useAppStore((s) => s.catalogUpdating);
  const uadBannerDismissed = useAppStore((s) => s.uadBannerDismissed);
  const setUadBannerDismissed = useAppStore((s) => s.setUadBannerDismissed);
  const otaDriftItems = useAppStore((s) => s.otaDriftItems);
  const otaDriftDismissed = useAppStore((s) => s.otaDriftDismissed);
  const setOtaDriftDismissed = useAppStore((s) => s.setOtaDriftDismissed);
  const includeCommunitySafeToClean = useAppStore((s) => s.includeCommunitySafeToClean);

  const [gplConsent, setGplConsent] = useState(false);
  const [draggingInspector, setDraggingInspector] = useState(false);
  const [viewportWidth, setViewportWidth] = useState<number>(() =>
    typeof window !== 'undefined' ? window.innerWidth : 1280,
  );

  const inspectorAsideRef = useRef<HTMLElement>(null);

  useEffect(() => {
    const onResize = () => setViewportWidth(window.innerWidth);
    window.addEventListener('resize', onResize);
    return () => window.removeEventListener('resize', onResize);
  }, []);

  const isNarrowDrawer = viewportWidth < DRAWER_BREAKPOINT_PX;
  const showFacetPane = !sidebarCollapsed && viewportWidth >= 900;

  const effectiveInspectorWidth = useMemo(() => {
    if (isNarrowDrawer) return Math.min(inspectorWidth, Math.max(300, viewportWidth - 40));
    const leftOffset = 52 + (showFacetPane ? 206 : 0);
    const maxAllowed = Math.max(300, Math.min(480, viewportWidth - leftOffset - 420));
    return Math.min(inspectorWidth, maxAllowed);
  }, [inspectorWidth, viewportWidth, isNarrowDrawer, showFacetPane]);

  // Zero-React-re-render drag for resizing the Side Inspector smoothly
  const handleStartInspectorResize = useCallback(
    (e: ReactMouseEvent<HTMLDivElement>) => {
      e.preventDefault();
      const startX = e.clientX;
      const startWidth = effectiveInspectorWidth;
      const leftOffset = 52 + (showFacetPane ? 206 : 0);
      const maxAllowed = Math.max(300, Math.min(480, window.innerWidth - leftOffset - 420));
      let latest = startWidth;

      setDraggingInspector(true);
      document.body.classList.add('is-resizing-panels');

      const onMove = (ev: MouseEvent) => {
        if (!Number.isFinite(ev.clientX)) return;
        const delta = startX - ev.clientX;
        latest = Math.min(maxAllowed, clampInspectorWidth(startWidth + delta));
        if (inspectorAsideRef.current) {
          inspectorAsideRef.current.style.width = `${latest}px`;
        }
      };

      const onUp = () => {
        window.removeEventListener('mousemove', onMove);
        window.removeEventListener('mouseup', onUp);
        document.body.classList.remove('is-resizing-panels');
        setDraggingInspector(false);
        setInspectorWidth(latest);
      };

      window.addEventListener('mousemove', onMove);
      window.addEventListener('mouseup', onUp);
    },
    [effectiveInspectorWidth, setInspectorWidth, showFacetPane],
  );

  const hasExternalUad = installedCatalogs.some((c) => c.kind === 'externalUadNg');
  const showUadOnboarding =
    Boolean(activeDevice) &&
    !loadingPackages &&
    rows.length > 0 &&
    !hasExternalUad &&
    !uadBannerDismissed;
  const showOtaDriftStrip =
    Boolean(activeDevice) &&
    !loadingPackages &&
    otaDriftItems.length > 0 &&
    !otaDriftDismissed;

  const safeToCleanCount = useMemo(
    () => rows.filter((r) => isEligibleSafeToClean(r, includeCommunitySafeToClean)).length,
    [rows, includeCommunitySafeToClean],
  );

  const communityRecommendedCount = useMemo(
    () =>
      rows.filter((r) => !r.safetyLocked && r.state === 'enabled' && isCommunityRecommended(r))
        .length,
    [rows],
  );

  const launcherCount = useMemo(
    () => rows.filter((r) => Boolean(r.hasLauncher)).length,
    [rows],
  );

  const tierCounts = useMemo(() => {
    const out: Record<ClassificationTier, number> = {
      recommended: 0,
      optional: 0,
      advanced: 0,
      expert: 0,
      unsafe: 0,
      unknown: 0,
    };
    for (const r of rows) {
      out[effectiveFilterTier(r, includeCommunitySafeToClean)] += 1;
    }
    return out;
  }, [rows, includeCommunitySafeToClean]);

  const soloTier = useMemo<ClassificationTier | null>(() => {
    const enabled = (Object.keys(tierFilters) as ClassificationTier[]).filter((k) => tierFilters[k]);
    return enabled.length === 1 ? enabled[0] : null;
  }, [tierFilters]);

  const filteredRows = useMemo(() => {
    const qRaw = searchQuery.trim().toLowerCase();
    const qNorm = qRaw ? normalizeSearchText(searchQuery) : '';
    const qCompact = qNorm ? compactSearchText(qNorm) : '';

    const list = rows.filter((r) => {
      if (categoryFilter === 'launcher' && !r.hasLauncher) return false;
      if (
        categoryFilter === 'safeToClean' &&
        !isEligibleSafeToClean(r, includeCommunitySafeToClean)
      ) {
        return false;
      }

      if (originFilter === 'user' && r.origin !== 'user') return false;
      if (originFilter === 'system' && r.origin === 'user') return false;
      if (statusFilter !== 'all' && r.state !== statusFilter) return false;
      if (
        categoryFilter !== 'safeToClean' &&
        !tierFilters[effectiveFilterTier(r, includeCommunitySafeToClean)]
      ) {
        return false;
      }

      if (!qRaw) return true;
      const idx = getRowSearchEntry(r);
      if (idx.pkgLower.includes(qRaw) || idx.nameLower.includes(qRaw)) {
        return true;
      }
      if (qNorm && idx.spaced.includes(qNorm)) return true;
      if (qCompact.length >= 2 && idx.compact.includes(qCompact)) return true;
      return false;
    });

    const getApkBytes = (pid: string, fallback?: number | null) =>
      detailsCache[pid]?.totalApkSizeBytes ?? iconStates[pid]?.sizeBytes ?? fallback ?? -1;

    list.sort((a, b) => {
      let ord = 0;
      switch (sortCol) {
        case 'packageId':
          ord =
            a.friendlyName.localeCompare(b.friendlyName, lang === 'vi' ? 'vi' : 'en') ||
            a.packageId.localeCompare(b.packageId);
          break;
        case 'apkSize':
          ord =
            getApkBytes(a.packageId, a.apkSizeBytes) - getApkBytes(b.packageId, b.apkSizeBytes) ||
            a.packageId.localeCompare(b.packageId);
          break;
        case 'state':
          ord =
            STATE_RANK[a.state] - STATE_RANK[b.state] || a.packageId.localeCompare(b.packageId);
          break;
        case 'tier': {
          const rankA = isCommunityRecommended(a) ? 0.5 : TIER_RANK[a.tier];
          const rankB = isCommunityRecommended(b) ? 0.5 : TIER_RANK[b.tier];
          ord = rankA - rankB || a.packageId.localeCompare(b.packageId);
          break;
        }
      }
      return sortAsc ? ord : -ord;
    });

    return list;
  }, [
    rows,
    searchQuery,
    categoryFilter,
    originFilter,
    statusFilter,
    tierFilters,
    includeCommunitySafeToClean,
    sortCol,
    sortAsc,
    lang,
    detailsCache,
    iconStates,
  ]);

  const eligibleSafeIds = useMemo(
    () =>
      filteredRows
        .filter((r) => isEligibleSafeToClean(r, includeCommunitySafeToClean))
        .map((r) => r.packageId),
    [filteredRows, includeCommunitySafeToClean],
  );

  const noExtraFilters = originFilter === 'all' && statusFilter === 'all' && soloTier === null;
  const hasActiveFilters =
    categoryFilter !== 'all' || countActiveFilters({ originFilter, statusFilter, tierFilters }) > 0;

  const facetItemCls = (active: boolean) =>
    `w-full h-[30px] px-3 rounded-full flex items-center justify-between gap-2 text-[13px] cursor-pointer transition-colors duration-100 ${
      active
        ? 'bg-[var(--accent-soft)] text-[var(--accent-text)] font-semibold'
        : 'text-[var(--text-secondary)] font-medium hover:bg-[var(--bg-control)] hover:text-[var(--text-primary)]'
    }`;

  return (
    <div className="relative flex-1 min-w-0 h-full flex overflow-hidden bg-[var(--bg-canvas)]">
      {/* ═══════════════════════════════════════════════════════════════
          ZONE 1: PERSISTENT COLLAPSIBLE FACET TREE (206PX — WIN11 FILES)
      ═══════════════════════════════════════════════════════════════ */}
      {showFacetPane && (
        <aside
          aria-label={t(lang, 'App Filters Tree', 'Cây bộ lọc ứng dụng')}
          className="w-[206px] shrink-0 h-full bg-[var(--bg-surface)] border-r border-[var(--border)] p-2.5 overflow-y-auto flex flex-col gap-3.5 select-none"
        >
          {/* Group 1: Quick Views (tablist preserved for keyboard & a11y parity) */}
          <div className="flex flex-col gap-0.5">
            <div className="px-2 pb-1 flex items-center justify-between gap-1">
              <span className="text-[11px] font-semibold uppercase tracking-[0.05em] text-[var(--text-muted)]">
                {t(lang, 'Quick Views', 'Lối tắt nhanh')}
              </span>
              {hasActiveFilters && (
                <button
                  type="button"
                  onClick={() => {
                    resetFilters();
                    setCategoryFilter('all');
                  }}
                  className="inline-flex items-center gap-1 text-[11px] font-medium text-[var(--accent-text)] hover:underline cursor-pointer shrink-0"
                >
                  <RotateCcw size={10.5} />
                  <span>{t(lang, 'Reset', 'Đặt lại')}</span>
                </button>
              )}
            </div>
            <div
              role="tablist"
              aria-label={t(lang, 'Primary app views', 'Nhóm ứng dụng chính')}
              className="flex flex-col gap-0.5"
            >
              {(
                [
                  ['all', t(lang, 'All', 'Tất cả'), counts.total],
                  ['launcher', t(lang, 'Home Screen', 'Màn hình chính'), launcherCount],
                  ['safeToClean', t(lang, 'Safe to Clean', 'Nên dọn'), safeToCleanCount],
                ] as const
              ).map(([val, label, count]) => {
                const active = categoryFilter === val && noExtraFilters;
                return (
                  <button
                    key={val}
                    type="button"
                    role="tab"
                    aria-selected={categoryFilter === val}
                    onClick={() => {
                      resetFilters();
                      setCategoryFilter(val);
                    }}
                    className={facetItemCls(active)}
                  >
                    <span className="truncate">{label}</span>
                    <span className="font-mono-code text-[11.5px] font-medium tabular-nums shrink-0">
                      {val === 'all' ? count : count > 0 ? `(${count})` : '0'}
                    </span>
                  </button>
                );
              })}
            </div>
          </div>

          {/* Group 2: App Origin */}
          <div className="flex flex-col gap-0.5">
            <div className="px-2 pb-1 text-[11px] font-semibold uppercase tracking-[0.05em] text-[var(--text-muted)]">
              {t(lang, 'Application Type', 'Loại ứng dụng')}
            </div>
            <button
              type="button"
              onClick={() => {
                setCategoryFilter('all');
                setOriginFilter(originFilter === 'user' ? 'all' : 'user');
              }}
              className={facetItemCls(originFilter === 'user')}
            >
              <span className="truncate">{t(lang, 'Installed', 'Cài thêm')}</span>
              <span className="font-mono-code text-[11.5px] font-medium tabular-nums">
                {counts.user}
              </span>
            </button>
            <button
              type="button"
              onClick={() => {
                setCategoryFilter('all');
                setOriginFilter(originFilter === 'system' ? 'all' : 'system');
              }}
              className={facetItemCls(originFilter === 'system')}
            >
              <span className="truncate">{t(lang, 'System', 'Hệ thống')}</span>
              <span className="font-mono-code text-[11.5px] font-medium tabular-nums">
                {counts.system + counts.updatedSystem}
              </span>
            </button>
          </div>

          {/* Group 3: Status */}
          <div className="flex flex-col gap-0.5">
            <div className="px-2 pb-1 text-[11px] font-semibold uppercase tracking-[0.05em] text-[var(--text-muted)]">
              {t(lang, 'Status', 'Trạng thái')}
            </div>
            {(
              [
                ['enabled', t(lang, 'Active', 'Đang bật'), counts.enabled],
                ['disabled', t(lang, 'Disabled', 'Đã tắt'), counts.disabled],
                ['uninstalledForUser', t(lang, 'Removed', 'Đã gỡ'), counts.uninstalledForUser],
              ] as const
            ).map(([val, label, count]) => (
              <button
                key={val}
                type="button"
                onClick={() => {
                  setCategoryFilter('all');
                  setStatusFilter(statusFilter === val ? 'all' : val);
                }}
                className={facetItemCls(statusFilter === val)}
              >
                <span className="truncate">{label}</span>
                <span className="font-mono-code text-[11.5px] font-medium tabular-nums">{count}</span>
              </button>
            ))}
          </div>

          {/* Group 4: Safety Classification */}
          <div className="flex flex-col gap-0.5">
            <div className="px-2 pb-1 text-[11px] font-semibold uppercase tracking-[0.05em] text-[var(--text-muted)]">
              {t(lang, 'Safety Classification', 'Phân loại an toàn')}
            </div>
            {FACET_TIERS.map((tier) => (
              <button
                key={tier}
                type="button"
                onClick={() => selectOnlyTier(soloTier === tier ? null : tier)}
                className={facetItemCls(soloTier === tier)}
              >
                <span className="truncate">{tierLabel(tier, lang)}</span>
                <span className="font-mono-code text-[11.5px] font-medium tabular-nums">
                  {tierCounts[tier]}
                </span>
              </button>
            ))}
          </div>
        </aside>
      )}

      {/* ═══════════════════════════════════════════════════════════════
          ZONE 2 & 3: COMMAND STRIP + DENSE GRID + ADAPTIVE DETAILS PANE
      ═══════════════════════════════════════════════════════════════ */}
      <div className="flex-1 min-w-0 h-full flex flex-col overflow-hidden">
        {/* Native 42px Contextual Command Strip */}
        <div className="shrink-0 min-h-[42px] px-3.5 py-1.5 bg-[var(--bg-surface)] border-b border-[var(--border)] flex flex-wrap items-center justify-between gap-2 select-none">
          <div className="flex items-center gap-2 min-w-0">
            <AppleIconButton
              aria-label={
                sidebarCollapsed
                  ? t(lang, 'Expand sidebar', 'Mở rộng cây bộ lọc')
                  : t(lang, 'Collapse sidebar', 'Thu gọn cây bộ lọc')
              }
              aria-expanded={!sidebarCollapsed}
              aria-keyshortcuts="Control+\\"
              title={
                sidebarCollapsed
                  ? t(lang, 'Show filter tree (Ctrl+\\)', 'Hiện cây bộ lọc (Ctrl+\\)')
                  : t(lang, 'Hide filter tree (Ctrl+\\)', 'Ẩn cây bộ lọc (Ctrl+\\)')
              }
              onClick={() => setSidebarCollapsed(!sidebarCollapsed)}
            >
              {sidebarCollapsed ? <PanelLeftOpen size={14.5} /> : <PanelLeftClose size={14.5} />}
            </AppleIconButton>

            <h1 className="text-[13.5px] font-semibold text-[var(--text-primary)] shrink-0">
              {t(lang, 'Apps', 'Ứng dụng')}
            </h1>
            {(!showFacetPane || filteredRows.length !== counts.total) && (
              <span className="text-[11.5px] font-mono-code text-[var(--text-muted)] tabular-nums truncate">
                {filteredRows.length !== counts.total
                  ? t(
                      lang,
                      `Showing ${filteredRows.length} of ${counts.total}`,
                      `Hiển thị ${filteredRows.length} / ${counts.total}`,
                    )
                  : `${counts.total} ${t(lang, 'total', 'tổng')} · ${counts.user} ${t(lang, 'installed', 'cài thêm')} · ${counts.system + counts.updatedSystem} ${t(lang, 'system', 'hệ thống')}`}
              </span>
            )}
          </div>

          <div className="flex items-center gap-1.5 shrink-0">
            {!showFacetPane && (
              <FilterPopover
                disabledCount={counts.disabled}
                removedCount={counts.uninstalledForUser}
              />
            )}

            <AppleIconButton
              active={inspectorOpen}
              aria-pressed={inspectorOpen}
              aria-keyshortcuts="Control+I"
              aria-label={
                inspectorOpen
                  ? t(lang, 'Hide Inspector', 'Ẩn chi tiết')
                  : t(lang, 'Show Inspector', 'Hiện chi tiết')
              }
              title={
                inspectorOpen
                  ? t(lang, 'Hide Inspector (Ctrl+I)', 'Ẩn bảng chi tiết (Ctrl+I)')
                  : t(lang, 'Show Inspector (Ctrl+I)', 'Hiện bảng chi tiết (Ctrl+I)')
              }
              onClick={() => setInspectorOpen(!inspectorOpen)}
            >
              {inspectorOpen ? (
                <PanelRightClose size={15} strokeWidth={1.8} />
              ) : (
                <PanelRightOpen size={15} strokeWidth={1.8} />
              )}
            </AppleIconButton>
          </div>
        </div>

        {/* Inline Alerts (OTA Drift & Optional UAD-NG Onboarding) */}
        {(showOtaDriftStrip || showUadOnboarding) && (
          <div className="shrink-0 px-3.5 py-2 border-b border-[var(--hairline)] bg-[var(--bg-surface)]/50 flex flex-col gap-2">
            <AnimatePresence>
              {showOtaDriftStrip && (
                <motion.section
                  key="ota-drift-banner"
                  aria-label={t(lang, 'Re-enabled Apps Alert', 'Ứng dụng từng tắt vừa tự bật lại')}
                  initial={reduced ? false : { opacity: 0, y: -4 }}
                  animate={{ opacity: 1, y: 0 }}
                  exit={reduced ? undefined : { opacity: 0, y: -4 }}
                  transition={reduced ? INSTANT_TRANSITION : SPRING_GENTLE}
                  className="rounded-[var(--radius-panel)] bg-[var(--warning-soft)] border border-[color-mix(in_srgb,var(--warning)_28%,transparent)] px-3 py-2 flex flex-wrap items-center justify-between gap-2"
                >
                  <div className="flex items-center gap-2 min-w-0 flex-1">
                    <ShieldAlert size={14.5} className="text-[var(--warning)] shrink-0" />
                    <span className="text-[12.5px] font-medium text-[var(--text-primary)] truncate">
                      {t(
                        lang,
                        `${otaDriftItems.length} previously disabled app(s) turned back on (${otaDriftItems
                          .slice(0, 2)
                          .map((i) => i.friendlyName)
                          .join(', ')}${otaDriftItems.length > 2 ? ', …' : ''}).`,
                        `${otaDriftItems.length} ứng dụng bạn từng tắt vừa tự bật lại (${otaDriftItems
                          .slice(0, 2)
                          .map((i) => i.friendlyName)
                          .join(', ')}${otaDriftItems.length > 2 ? ', …' : ''}).`,
                      )}
                    </span>
                  </div>
                  <div className="flex items-center gap-1.5 shrink-0">
                    <AppleButton
                      variant="primary"
                      size="compact"
                      onClick={() =>
                        onRequestDryRun(
                          otaDriftItems.map((i) => ({
                            packageId: i.packageId,
                            action: 'disable',
                          })),
                        )
                      }
                    >
                      {t(lang, 'Review & Re-disable', 'Xem & Tắt lại')}
                    </AppleButton>
                    <AppleIconButton
                      size="sm"
                      aria-label={t(lang, 'Dismiss OTA alert', 'Ẩn cảnh báo OTA')}
                      onClick={() => setOtaDriftDismissed(true)}
                    >
                      <X size={13.5} />
                    </AppleIconButton>
                  </div>
                </motion.section>
              )}
            </AnimatePresence>

            <AnimatePresence>
              {showUadOnboarding && (
                <motion.section
                  key="uad-onboarding-banner"
                  aria-label={t(
                    lang,
                    'Optional UAD-NG Community List',
                    'Từ điển cộng đồng UAD-NG tùy chọn',
                  )}
                  initial={reduced ? false : { opacity: 0, y: -4 }}
                  animate={{ opacity: 1, y: 0 }}
                  exit={reduced ? undefined : { opacity: 0, y: -4 }}
                  transition={reduced ? INSTANT_TRANSITION : SPRING_GENTLE}
                  className="rounded-[var(--radius-panel)] bg-[var(--bg-elevated)] border border-[var(--border)] px-3.5 py-2.5 flex flex-col gap-2"
                >
                  <div className="flex items-start justify-between gap-2">
                    <div className="flex items-start gap-2 min-w-0">
                      <Database size={14.5} className="text-[var(--accent-text)] shrink-0 mt-0.5" />
                      <div className="min-w-0">
                        <div className="text-[13px] font-semibold text-[var(--text-primary)]">
                          {t(
                            lang,
                            'Add Community App Descriptions (UAD-NG)',
                            'Xem thêm mô tả ứng dụng từ cộng đồng (UAD-NG)',
                          )}
                          {coverage.totalPackages > 0 && (
                            <span className="ml-2 font-normal text-[12px] text-[var(--text-muted)] tabular-nums">
                              ({t(lang, 'Described', 'Đã có mô tả')}:{' '}
                              {coverage.classifiedPercent.toFixed(1)}% · {coverage.unknownPackages}{' '}
                              {t(lang, 'not described yet', 'chưa có mô tả')})
                            </span>
                          )}
                        </div>
                        <p className="mt-0.5 text-[12px] text-[var(--text-muted)] leading-snug">
                          {lang === 'vi' ? UAD_NG_NOTICE_VI : UAD_NG_NOTICE_EN}
                        </p>
                      </div>
                    </div>
                    <AppleIconButton
                      size="sm"
                      aria-label={t(lang, 'Dismiss', 'Ẩn gợi ý')}
                      onClick={() => setUadBannerDismissed(true)}
                    >
                      <X size={13.5} />
                    </AppleIconButton>
                  </div>

                  <div className="flex flex-wrap items-center justify-between gap-2 pt-0.5">
                    <AppleCheckbox
                      size="sm"
                      align="start"
                      checked={gplConsent}
                      onChange={setGplConsent}
                      className="text-[12.5px] text-[var(--text-primary)]"
                      label={t(
                        lang,
                        'I accept the GNU GPL-3.0 license and consent to load UAD-NG locally',
                        'Tôi đồng ý giấy phép GNU GPL-3.0 để tải từ điển UAD-NG về máy',
                      )}
                    />

                    <AppleButton
                      variant="primary"
                      size="compact"
                      disabled={!gplConsent || catalogUpdating}
                      icon={
                        catalogUpdating ? (
                          <Loader2 size={13.5} className="animate-spin" />
                        ) : (
                          <Download size={13.5} />
                        )
                      }
                      onClick={() => void desktopApi.downloadUadCatalog(true)}
                    >
                      {t(lang, 'Download UAD-NG', 'Tải UAD-NG')}
                    </AppleButton>
                  </div>
                </motion.section>
              )}
            </AnimatePresence>
          </div>
        )}

        {/* Grid + Right-Docked Details Pane */}
        <div className="flex-1 min-h-0 flex flex-row overflow-hidden">
          {/* Main Data Grid Container */}
          <div className="flex-1 min-w-0 min-h-0 flex flex-col">
            {loadingPackages ? (
              <div className="flex-1 flex flex-col items-center justify-center gap-3 text-[var(--text-muted)]">
                <Loader2 size={24} className="animate-spin text-[var(--accent-bright)]" />
                <p className="type-body">
                  {t(lang, 'Loading apps from device...', 'Đang tải danh sách ứng dụng...')}
                </p>
              </div>
            ) : !activeDevice ? (
              <div className="flex-1 flex flex-col items-center justify-center text-center max-w-[400px] mx-auto gap-2 px-6">
                <Smartphone size={32} strokeWidth={1.5} className="text-[var(--text-muted)] mb-1" />
                <h2 className="type-title-2 text-[var(--text-primary)]">
                  {t(lang, 'Connect an Android Device', 'Kết nối điện thoại Android')}
                </h2>
                <p className="type-body text-[var(--text-muted)]">
                  {t(
                    lang,
                    'Plug in via USB with USB Debugging enabled, or connect over Wi-Fi in Settings.',
                    'Cắm cáp USB (đã bật Gỡ lỗi USB) hoặc kết nối qua Wi-Fi trong mục Cài đặt.',
                  )}
                </p>
              </div>
            ) : (
              <>
                <PackageTable rows={filteredRows} onRequestDryRun={onRequestDryRun} />
                <div className="px-3.5 pb-2.5 shrink-0 empty:hidden">
                  <SelectionBar
                    onRequestDryRun={onRequestDryRun}
                    eligibleSafeIds={eligibleSafeIds}
                    communityRecommendedCount={communityRecommendedCount}
                  />
                </div>
              </>
            )}
          </div>

          {/* Subtle Resize Handle (Side Docked Mode Only) */}
          {inspectorOpen && !isNarrowDrawer && (
            <div
              role="separator"
              aria-orientation="vertical"
              aria-label={t(lang, 'Resize inspector panel', 'Thay đổi chiều rộng bảng chi tiết')}
              aria-valuenow={effectiveInspectorWidth}
              aria-valuemin={300}
              aria-valuemax={480}
              data-dragging={draggingInspector ? 'true' : undefined}
              title={t(
                lang,
                'Drag to resize Inspector · Double-click to reset',
                'Kéo để đổi chiều rộng chi tiết · Nhấp đúp để đặt lại mặc định',
              )}
              onMouseDown={handleStartInspectorResize}
              onDoubleClick={() => setInspectorWidth(DEFAULT_INSPECTOR_WIDTH)}
              className="resize-handle"
            />
          )}

          {/* Narrow Window Overlay Scrim when Inspector acts as Drawer */}
          <AnimatePresence>
            {inspectorOpen && isNarrowDrawer && (
              <motion.div
                key="inspector-drawer-scrim"
                initial={reduced ? false : { opacity: 0 }}
                animate={{ opacity: 1 }}
                exit={reduced ? undefined : { opacity: 0 }}
                transition={reduced ? INSTANT_TRANSITION : SPRING_GENTLE}
                onClick={() => setInspectorOpen(false)}
                className="apple-scrim fixed inset-0 top-[var(--titlebar-h)] z-30"
              />
            )}
          </AnimatePresence>

          {/* Right Details Pane (Drawer on narrow windows, docked on right otherwise) */}
          {isNarrowDrawer ? (
            <AnimatePresence initial={false}>
              {inspectorOpen && (
                <PackageInspector
                  key="inspector-drawer"
                  asideRef={inspectorAsideRef}
                  width={effectiveInspectorWidth}
                  isDrawer
                  onRequestDryRun={onRequestDryRun}
                />
              )}
            </AnimatePresence>
          ) : (
            inspectorOpen && (
              <PackageInspector
                key="inspector-docked"
                asideRef={inspectorAsideRef}
                width={effectiveInspectorWidth}
                isDrawer={false}
                onRequestDryRun={onRequestDryRun}
              />
            )
          )}
        </div>
      </div>
    </div>
  );
}
