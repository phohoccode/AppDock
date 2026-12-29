import {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  type MouseEvent as ReactMouseEvent,
} from 'react';
import {
  Bookmark,
  Check,
  Database,
  Download,
  FolderOpen,
  Loader2,
  PanelRightClose,
  PanelRightOpen,
  Radar,
  SlidersHorizontal,
  Smartphone,
  X,
} from 'lucide-react';
import { AnimatePresence, motion } from 'motion/react';
import { desktopApi } from '../api/tauri';
import { t, tierLabel, UAD_NG_NOTICE_EN, UAD_NG_NOTICE_VI } from '../lib/i18n';
import { INSTANT_TRANSITION, SPRING_GENTLE } from '../lib/motion';
import {
  clampInspectorWidth,
  DEFAULT_INSPECTOR_WIDTH,
  useAppStore,
} from '../store/useAppStore';
import type { ActionItemInput, CategoryFilter, ClassificationTier } from '../types/ipc';
import {
  AppleButton,
  AppleCheckbox,
  AppleIconButton,
  AppleSearchField,
  SegmentedControl,
} from '../components/AppleControls';
import { ColumnsPopover } from '../components/ColumnsPopover';
import { PackageInspector } from '../components/PackageInspector';
import { PackageTable } from '../components/PackageTable';
import { SelectionBar } from '../components/SelectionBar';

const TIERS: ClassificationTier[] = [
  'recommended',
  'optional',
  'advanced',
  'expert',
  'unsafe',
  'unknown',
];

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

const ORIGIN_RANK = {
  user: 0,
  updatedSystem: 1,
  system: 2,
};

const DRAWER_BREAKPOINT_PX = 1040;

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
  const setLoadingStorage = useAppStore((s) => s.setLoadingStorage);
  const storageOverview = useAppStore((s) => s.storageOverview);
  const setStorageOverview = useAppStore((s) => s.setStorageOverview);
  const riskSignals = useAppStore((s) => s.riskSignals);
  const setRiskSignals = useAppStore((s) => s.setRiskSignals);
  const setForegroundReport = useAppStore((s) => s.setForegroundReport);
  const setFocusedPackage = useAppStore((s) => s.setFocusedPackage);
  const detailsCache = useAppStore((s) => s.detailsCache);
  const iconStates = useAppStore((s) => s.iconStates);
  const visibleColumns = useAppStore((s) => s.visibleColumns);
  const toggleTableColumn = useAppStore((s) => s.toggleTableColumn);
  const searchQuery = useAppStore((s) => s.searchQuery);
  const setSearchQuery = useAppStore((s) => s.setSearchQuery);
  const categoryFilter = useAppStore((s) => s.categoryFilter);
  const setCategoryFilter = useAppStore((s) => s.setCategoryFilter);
  const tierFilters = useAppStore((s) => s.tierFilters);
  const toggleTierFilter = useAppStore((s) => s.toggleTierFilter);
  const showAdvancedFilters = useAppStore((s) => s.showAdvancedFilters);
  const setShowAdvancedFilters = useAppStore((s) => s.setShowAdvancedFilters);
  const sortCol = useAppStore((s) => s.sortCol);
  const sortAsc = useAppStore((s) => s.sortAsc);
  const inspectorOpen = useAppStore((s) => s.inspectorOpen);
  const setInspectorOpen = useAppStore((s) => s.setInspectorOpen);
  const inspectorWidth = useAppStore((s) => s.inspectorWidth);
  const setInspectorWidth = useAppStore((s) => s.setInspectorWidth);
  const selectAllSafeRecommended = useAppStore((s) => s.selectAllSafeRecommended);
  const reduced = useAppStore((s) => s.reducedEffects);
  const coverage = useAppStore((s) => s.coverage);
  const installedCatalogs = useAppStore((s) => s.installedCatalogs);
  const catalogUpdating = useAppStore((s) => s.catalogUpdating);
  const uadBannerDismissed = useAppStore((s) => s.uadBannerDismissed);
  const setUadBannerDismissed = useAppStore((s) => s.setUadBannerDismissed);
  const pushToast = useAppStore((s) => s.pushToast);

  const [gplConsent, setGplConsent] = useState(false);
  const [findingAd, setFindingAd] = useState(false);
  const [draggingInspector, setDraggingInspector] = useState(false);
  const [viewportWidth, setViewportWidth] = useState<number>(() =>
    typeof window !== 'undefined' ? window.innerWidth : 1280,
  );

  const searchInputRef = useRef<HTMLInputElement>(null);
  const inspectorAsideRef = useRef<HTMLElement>(null);

  useEffect(() => {
    const onResize = () => setViewportWidth(window.innerWidth);
    window.addEventListener('resize', onResize);
    return () => window.removeEventListener('resize', onResize);
  }, []);

  const isNarrowDrawer = viewportWidth < DRAWER_BREAKPOINT_PX;

  // Compute safe docked inspector width so Main Workspace always retains >= 460px
  const effectiveInspectorWidth = useMemo(() => {
    if (isNarrowDrawer) return Math.min(inspectorWidth, Math.max(300, viewportWidth - 40));
    const maxAllowed = Math.max(300, Math.min(480, viewportWidth - 192 - 460));
    return Math.min(inspectorWidth, maxAllowed);
  }, [inspectorWidth, viewportWidth, isNarrowDrawer]);

  // Zero-React-re-render drag for resizing the Inspector smoothly
  const handleStartInspectorResize = useCallback(
    (e: ReactMouseEvent<HTMLDivElement>) => {
      e.preventDefault();
      const startX = e.clientX;
      const startWidth = effectiveInspectorWidth;
      const maxAllowed = Math.max(300, Math.min(480, window.innerWidth - 192 - 460));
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
    [effectiveInspectorWidth, setInspectorWidth],
  );

  const hasExternalUad = installedCatalogs.some((c) => c.kind === 'externalUadNg');
  const showUadOnboarding =
    Boolean(activeDevice) &&
    !loadingPackages &&
    rows.length > 0 &&
    !hasExternalUad &&
    !uadBannerDismissed;

  const handleImportUadLocal = async () => {
    try {
      const path = await desktopApi.pickJsonFile('UAD-NG JSON');
      if (path) {
        await desktopApi.importUadCatalog(path, true);
      }
    } catch (e) {
      pushToast({ level: 'error', en: String(e), vi: String(e) });
    }
  };

  const handleScanStorageAndRisk = useCallback(async () => {
    setLoadingStorage(true);
    try {
      const [ov, sig] = await Promise.all([
        desktopApi.loadStorageOverview(),
        desktopApi.loadRiskSignals(),
      ]);
      setStorageOverview(ov);
      setRiskSignals(sig);
      if (!visibleColumns.storage) toggleTableColumn('storage');
      pushToast({
        level: 'success',
        en: ov.supported
          ? `Loaded storage stats for ${Object.keys(ov.packages).length} app(s) and privacy signals.`
          : 'Privacy signals loaded (device did not report per-app diskstats).',
        vi: ov.supported
          ? `Đã đo dung lượng cho ${Object.keys(ov.packages).length} ứng dụng và quét tín hiệu quyền.`
          : 'Đã quét tín hiệu quyền (thiết bị không báo chi tiết dung lượng từng app).',
      });
    } catch (e) {
      pushToast({ level: 'error', en: String(e), vi: String(e) });
    } finally {
      setLoadingStorage(false);
    }
  }, [setLoadingStorage, setStorageOverview, setRiskSignals, visibleColumns.storage, toggleTableColumn, pushToast]);

  // Listen for native Ctrl+K / Ctrl+F search focus shortcut
  useEffect(() => {
    const onFocusSearch = () => {
      searchInputRef.current?.focus();
      searchInputRef.current?.select();
    };
    window.addEventListener('appdock:focus-search', onFocusSearch);
    return () => window.removeEventListener('appdock:focus-search', onFocusSearch);
  }, []);

  const handleQuickFindActiveAd = useCallback(async () => {
    if (!activeDevice || findingAd) return;
    setFindingAd(true);
    try {
      const rep = await desktopApi.findPopupAdCulprit();
      setForegroundReport(rep);
      const culprit = rep.overlayWindows[0]?.packageId ?? rep.focusedPackage;
      if (culprit) {
        setFocusedPackage(culprit);
        setInspectorOpen(true);
        pushToast({
          level: 'info',
          en: `Detected active app: ${culprit}${
            rep.overlayWindows.length > 0 ? ` (${rep.overlayWindows.length} overlay window(s))` : ''
          }`,
          vi: `Phát hiện app đang nổi: ${culprit}${
            rep.overlayWindows.length > 0 ? ` (${rep.overlayWindows.length} cửa sổ phủ)` : ''
          }`,
        });
      } else {
        pushToast({
          level: 'info',
          en: 'No active foreground app or overlay window detected.',
          vi: 'Chưa phát hiện ứng dụng nổi hoặc lớp phủ nào.',
        });
      }
    } catch (e) {
      pushToast({ level: 'error', en: String(e), vi: String(e) });
    } finally {
      setFindingAd(false);
    }
  }, [activeDevice, findingAd, setForegroundReport, setFocusedPackage, setInspectorOpen, pushToast]);

  const safeToCleanCount = useMemo(
    () =>
      rows.filter(
        (r) => !r.safetyLocked && r.tier === 'recommended' && r.state === 'enabled',
      ).length,
    [rows],
  );

  const launcherCount = useMemo(
    () => rows.filter((r) => Boolean(r.hasLauncher)).length,
    [rows],
  );

  const riskPackageSet = useMemo(() => {
    const set = new Set<string>();
    if (riskSignals) {
      for (const p of riskSignals.accessibilityPackages) set.add(p);
      for (const p of riskSignals.notificationListenerPackages) set.add(p);
      for (const p of riskSignals.deviceAdminPackages) set.add(p);
    }
    for (const [pid, d] of Object.entries(detailsCache)) {
      if (
        d.risk?.popupAdCandidate ||
        d.risk?.level === 'high' ||
        d.risk?.level === 'elevated'
      ) {
        set.add(pid);
      }
    }
    return set;
  }, [riskSignals, detailsCache]);

  const riskCount = useMemo(
    () => rows.filter((r) => riskPackageSet.has(r.packageId)).length,
    [rows, riskPackageSet],
  );

  const searchIndex = useMemo(() => {
    const map = new Map<string, { spaced: string; compact: string }>();
    for (const r of rows) {
      const combined = `${r.friendlyName} ${r.packageId} ${r.summaryEn} ${r.summaryVi}`;
      const spaced = normalizeSearchText(combined);
      map.set(r.packageId, { spaced, compact: compactSearchText(spaced) });
    }
    return map;
  }, [rows]);

  const filteredRows = useMemo(() => {
    const qRaw = searchQuery.trim().toLowerCase();
    const qNorm = normalizeSearchText(searchQuery);
    const qCompact = compactSearchText(qNorm);
    const list = rows.filter((r) => {
      let catOk = true;
      if (categoryFilter === 'launcher') {
        catOk = Boolean(r.hasLauncher);
      } else if (categoryFilter === 'safeToClean') {
        catOk = !r.safetyLocked && r.tier === 'recommended' && r.state === 'enabled';
      } else if (categoryFilter === 'risk') {
        catOk = riskPackageSet.has(r.packageId);
      } else if (categoryFilter === 'user') {
        catOk = r.origin === 'user';
      } else if (categoryFilter === 'system') {
        catOk = r.origin === 'system' || r.origin === 'updatedSystem';
      } else if (categoryFilter === 'disabled') {
        catOk = r.state === 'disabled';
      } else if (categoryFilter === 'uninstalledForUser') {
        catOk = r.state === 'uninstalledForUser';
      }
      if (!catOk) return false;
      if (categoryFilter !== 'safeToClean' && !tierFilters[r.tier]) return false;
      if (!qRaw) return true;
      if (
        r.packageId.toLowerCase().includes(qRaw) ||
        r.friendlyName.toLowerCase().includes(qRaw)
      ) {
        return true;
      }
      const idx = searchIndex.get(r.packageId);
      if (!idx) return false;
      if (qNorm && idx.spaced.includes(qNorm)) return true;
      if (qCompact.length >= 2 && idx.compact.includes(qCompact)) return true;
      return false;
    });

    const getApkBytes = (pid: string) =>
      detailsCache[pid]?.totalApkSizeBytes ?? iconStates[pid]?.sizeBytes ?? -1;
    const getStorageTotal = (pid: string) => {
      const st = detailsCache[pid]?.storageBytes ?? storageOverview?.packages[pid];
      if (!st) return -1;
      return (st.appBytes ?? 0) + (st.dataBytes ?? 0) + (st.cacheBytes ?? 0);
    };
    const getUserData = (pid: string) =>
      detailsCache[pid]?.storageBytes?.dataBytes ?? storageOverview?.packages[pid]?.dataBytes ?? -1;
    const getCache = (pid: string) =>
      detailsCache[pid]?.storageBytes?.cacheBytes ?? storageOverview?.packages[pid]?.cacheBytes ?? -1;

    list.sort((a, b) => {
      let ord = 0;
      switch (sortCol) {
        case 'packageId':
          ord =
            a.friendlyName.localeCompare(b.friendlyName, lang === 'vi' ? 'vi' : 'en') ||
            a.packageId.localeCompare(b.packageId);
          break;
        case 'apkSize':
          ord = getApkBytes(a.packageId) - getApkBytes(b.packageId) || a.packageId.localeCompare(b.packageId);
          break;
        case 'storage':
          ord =
            getStorageTotal(a.packageId) - getStorageTotal(b.packageId) ||
            a.packageId.localeCompare(b.packageId);
          break;
        case 'userData':
          ord =
            getUserData(a.packageId) - getUserData(b.packageId) ||
            a.packageId.localeCompare(b.packageId);
          break;
        case 'cache':
          ord =
            getCache(a.packageId) - getCache(b.packageId) ||
            a.packageId.localeCompare(b.packageId);
          break;
        case 'type':
          ord =
            ORIGIN_RANK[a.origin] - ORIGIN_RANK[b.origin] ||
            a.packageId.localeCompare(b.packageId);
          break;
        case 'version':
          ord = (detailsCache[a.packageId]?.versionName ?? '').localeCompare(
            detailsCache[b.packageId]?.versionName ?? '',
          );
          break;
        case 'lastUpdate':
          ord = (detailsCache[a.packageId]?.lastUpdateTime ?? '').localeCompare(
            detailsCache[b.packageId]?.lastUpdateTime ?? '',
          );
          break;
        case 'state':
          ord = STATE_RANK[a.state] - STATE_RANK[b.state] || a.packageId.localeCompare(b.packageId);
          break;
        case 'tier':
          ord = TIER_RANK[a.tier] - TIER_RANK[b.tier] || a.packageId.localeCompare(b.packageId);
          break;
      }
      return sortAsc ? ord : -ord;
    });

    return list;
  }, [
    rows,
    searchIndex,
    searchQuery,
    categoryFilter,
    tierFilters,
    sortCol,
    sortAsc,
    lang,
    detailsCache,
    iconStates,
    storageOverview,
    riskPackageSet,
  ]);

  const segVal: CategoryFilter =
    categoryFilter === 'uninstalledForUser' ? 'all' : categoryFilter;
  const safeLabel =
    safeToCleanCount > 0
      ? `${t(lang, 'Safe to Clean', 'Nên dọn')} (${safeToCleanCount})`
      : t(lang, 'Safe to Clean', 'Nên dọn');
  const launcherLabel =
    launcherCount > 0
      ? `${t(lang, 'Home Screen', 'Màn hình chính')} (${launcherCount})`
      : t(lang, 'Home Screen', 'Màn hình chính');
  const riskLabel =
    riskCount > 0
      ? `${t(lang, 'Ad / Risk', 'Nghi quảng cáo')} (${riskCount})`
      : t(lang, 'Ad / Risk', 'Nghi quảng cáo');

  return (
    <div className="relative flex-1 min-w-0 h-full flex overflow-hidden">
      {/* Main Workspace Column */}
      <div className="flex-1 min-w-0 h-full flex flex-col px-5 py-4 overflow-hidden">
        {/* Toolbar Row 1: Page Title + Stats + Utility Controls */}
        <div className="flex flex-wrap items-center justify-between gap-2 shrink-0">
          <div className="flex items-baseline gap-2.5 min-w-0">
            <h1 className="type-large-title text-[var(--text-primary)]">
              {t(lang, 'Apps', 'Ứng dụng')}
            </h1>
            <span className="type-subheadline text-[var(--text-muted)] tabular-nums truncate">
              {counts.total} {t(lang, 'total', 'tổng')} · {counts.user}{' '}
              {t(lang, 'user', 'người dùng')} · {counts.system + counts.updatedSystem}{' '}
              {t(lang, 'system', 'hệ thống')}
            </span>
          </div>

          <div className="flex items-center gap-2 shrink-0">
            <AppleButton
              variant="secondary"
              disabled={!activeDevice || loadingPackages || findingAd}
              icon={
                findingAd ? (
                  <Loader2 size={14} className="animate-spin text-[var(--accent)]" />
                ) : (
                  <Radar size={14} className="text-[var(--warning)]" />
                )
              }
              title={t(
                lang,
                'Identify the app currently showing on screen or drawing pop-up overlays.',
                'Bắt nhanh ứng dụng đang hiển thị trên màn hình hoặc vẽ lớp phủ quảng cáo.',
              )}
              onClick={() => void handleQuickFindActiveAd()}
            >
              <span className="hidden xl:inline">{t(lang, 'Find Active Ad', 'Bắt quảng cáo')}</span>
            </AppleButton>
            <ColumnsPopover onLoadStorage={() => void handleScanStorageAndRisk()} />
            <AppleButton
              variant="secondary"
              disabled={!activeDevice || loadingPackages}
              icon={<Bookmark size={14} className="text-[var(--text-muted)]" />}
              title={t(
                lang,
                'Save which apps are enabled or removed (does not back up app data).',
                'Lưu danh sách trạng thái bật/tắt/gỡ ứng dụng (không sao lưu dữ liệu trong app).',
              )}
              onClick={() => void desktopApi.captureSnapshot('Saved state')}
            >
              <span className="hidden lg:inline">{t(lang, 'Save State', 'Lưu trạng thái')}</span>
            </AppleButton>
            <AppleButton
              variant="secondary"
              icon={
                inspectorOpen ? (
                  <PanelRightClose size={14} className="text-[var(--text-muted)]" />
                ) : (
                  <PanelRightOpen size={14} className="text-[var(--text-muted)]" />
                )
              }
              title={
                inspectorOpen
                  ? t(lang, 'Hide Info (Ctrl+I)', 'Ẩn chi tiết (Ctrl+I)')
                  : t(lang, 'Show Info (Ctrl+I)', 'Xem chi tiết (Ctrl+I)')
              }
              aria-keyshortcuts="Control+I"
              onClick={() => setInspectorOpen(!inspectorOpen)}
            >
              <span className="hidden md:inline">
                {inspectorOpen ? t(lang, 'Hide Info', 'Ẩn chi tiết') : t(lang, 'Show Info', 'Xem chi tiết')}
              </span>
            </AppleButton>
          </div>
        </div>

        {/* Toolbar Row 2: Category Segmented Control + Expanding Search + Filters */}
        <div className="mt-3 flex flex-wrap items-center gap-2 shrink-0">
          <SegmentedControl
            layoutId="apps-category-pill"
            ariaLabel={t(lang, 'Filter apps by category', 'Lọc ứng dụng theo nhóm')}
            value={segVal}
            onChange={setCategoryFilter}
            options={[
              { value: 'all', label: t(lang, 'All', 'Tất cả') },
              ...(launcherCount > 0 ? [{ value: 'launcher' as const, label: launcherLabel }] : []),
              { value: 'safeToClean', label: safeLabel },
              ...(riskCount > 0 || categoryFilter === 'risk'
                ? [{ value: 'risk' as const, label: riskLabel }]
                : []),
              { value: 'user', label: t(lang, 'User', 'Người dùng') },
              { value: 'system', label: t(lang, 'System', 'Hệ thống') },
              { value: 'disabled', label: t(lang, 'Disabled', 'Đã tắt') },
            ]}
          />

          <AppleSearchField
            ref={searchInputRef}
            value={searchQuery}
            onChange={setSearchQuery}
            placeholder={t(lang, 'Search apps...', 'Tìm ứng dụng...')}
            ariaLabel={t(lang, 'Search apps', 'Tìm ứng dụng')}
            clearAriaLabel={t(lang, 'Clear search', 'Xóa tìm kiếm')}
            shortcutHint="Ctrl K"
            className="flex-1 min-w-[180px]"
          />

          <div className="flex items-center gap-2 shrink-0">
            <AppleButton
              variant="toggle"
              active={showAdvancedFilters}
              icon={<SlidersHorizontal size={14} />}
              onClick={() => setShowAdvancedFilters(!showAdvancedFilters)}
            >
              {t(lang, 'Filters', 'Bộ lọc')}
            </AppleButton>

            {categoryFilter === 'safeToClean' && safeToCleanCount > 0 && (
              <AppleButton
                variant="primary"
                icon={<Check size={14} />}
                onClick={() =>
                  selectAllSafeRecommended(
                    filteredRows
                      .filter(
                        (r) => !r.safetyLocked && r.tier === 'recommended' && r.state === 'enabled',
                      )
                      .map((r) => r.packageId),
                  )
                }
              >
                {t(lang, 'Select All Safe', 'Chọn tất cả mục an toàn')}
              </AppleButton>
            )}
          </div>
        </div>

        {/* Collapsible Safety Tier Filter Bar */}
        <AnimatePresence>
          {showAdvancedFilters && (
            <motion.div
              key="advanced-tier-filters"
              initial={reduced ? false : { opacity: 0, y: -4 }}
              animate={{ opacity: 1, y: 0 }}
              exit={reduced ? undefined : { opacity: 0, y: -4 }}
              transition={reduced ? INSTANT_TRANSITION : SPRING_GENTLE}
              className="shrink-0 mt-2 px-3 py-2 rounded-[var(--radius-panel)] apple-card-specular border flex flex-wrap items-center gap-x-4 gap-y-1.5 text-[13px]"
            >
              <span className="type-footnote font-semibold text-[var(--text-muted)]">
                {t(lang, 'Safety Levels:', 'Mức độ an toàn:')}
              </span>
              {TIERS.map((tier) => (
                <AppleCheckbox
                  key={tier}
                  size="sm"
                  checked={tierFilters[tier]}
                  onChange={() => toggleTierFilter(tier)}
                  label={tierLabel(tier, lang)}
                  className="text-[var(--text-primary)]"
                />
              ))}
              <span className="h-4 w-px bg-[var(--border)]" />
              <AppleButton
                variant="toggle"
                size="compact"
                active={categoryFilter === 'uninstalledForUser'}
                onClick={() =>
                  setCategoryFilter(
                    categoryFilter === 'uninstalledForUser' ? 'all' : 'uninstalledForUser',
                  )
                }
              >
                {t(lang, 'Removed', 'Đã gỡ')} ({counts.uninstalledForUser})
              </AppleButton>
            </motion.div>
          )}
        </AnimatePresence>

        {/* Optional Community Catalog (UAD-NG) Onboarding Banner */}
        <AnimatePresence>
          {showUadOnboarding && (
            <motion.section
              key="uad-onboarding-banner"
              aria-label={t(
                lang,
                'Optional UAD-NG Community List',
                'Danh sách cộng đồng UAD-NG tùy chọn',
              )}
              initial={reduced ? false : { opacity: 0, y: -4 }}
              animate={{ opacity: 1, y: 0 }}
              exit={reduced ? undefined : { opacity: 0, y: -4 }}
              transition={reduced ? INSTANT_TRANSITION : SPRING_GENTLE}
              className="shrink-0 mt-2.5 rounded-[var(--radius-panel)] apple-card-specular border px-3.5 py-3 flex flex-col gap-2"
            >
              <div className="flex items-start justify-between gap-2">
                <div className="flex items-start gap-2.5 min-w-0">
                  <Database size={16} className="text-[var(--accent)] shrink-0 mt-0.5" />
                  <div className="min-w-0">
                    <div className="text-[13.5px] font-semibold text-[var(--text-primary)]">
                      {t(
                        lang,
                        'Improve Cleanup Suggestions with Community List (UAD-NG)',
                        'Bổ sung gợi ý dọn dẹp từ cộng đồng (UAD-NG)',
                      )}
                      {coverage.totalPackages > 0 && (
                        <span className="ml-2 font-normal text-[12.5px] text-[var(--text-muted)] tabular-nums">
                          ({coverage.classifiedPercent.toFixed(1)}%{' '}
                          {t(lang, 'recognized', 'đã nhận diện')} · {coverage.unknownPackages}{' '}
                          {t(lang, 'unknown', 'chưa rõ')})
                        </span>
                      )}
                    </div>
                    <p className="mt-0.5 text-[12px] text-[var(--text-muted)] leading-relaxed">
                      {lang === 'vi' ? UAD_NG_NOTICE_VI : UAD_NG_NOTICE_EN}{' '}
                      {t(
                        lang,
                        'Kept separate from AppDock built-in rules; safety locks always take priority.',
                        'Lưu tách biệt, không ảnh hưởng đến bảo vệ an toàn của AppDock.',
                      )}
                    </p>
                  </div>
                </div>
                <AppleIconButton
                  size="sm"
                  aria-label={t(lang, 'Dismiss', 'Ẩn gợi ý')}
                  onClick={() => setUadBannerDismissed(true)}
                >
                  <X size={14} />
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
                    'Tôi đồng ý giấy phép GNU GPL-3.0 để tải/nạp dữ liệu UAD-NG cục bộ',
                  )}
                />

                <div className="flex items-center gap-2 shrink-0">
                  <AppleButton
                    variant="primary"
                    size="compact"
                    disabled={!gplConsent || catalogUpdating}
                    icon={
                      catalogUpdating ? (
                        <Loader2 size={13} className="animate-spin" />
                      ) : (
                        <Download size={13} />
                      )
                    }
                    onClick={() => void desktopApi.downloadUadCatalog(true)}
                  >
                    {t(lang, 'Download UAD-NG', 'Tải UAD-NG')}
                  </AppleButton>
                  <AppleButton
                    variant="secondary"
                    size="compact"
                    disabled={!gplConsent || catalogUpdating}
                    icon={<FolderOpen size={13} className="text-[var(--text-muted)]" />}
                    onClick={() => void handleImportUadLocal()}
                  >
                    {t(lang, 'Import JSON...', 'Nhập JSON...')}
                  </AppleButton>
                </div>
              </div>
            </motion.section>
          )}
        </AnimatePresence>

        {/* Table / Loading / Empty State */}
        <div className="mt-3 flex-1 min-h-0 flex flex-col">
          {loadingPackages ? (
            <div className="flex-1 flex flex-col items-center justify-center gap-3 text-[var(--text-muted)]">
              <Loader2 size={28} className="animate-spin text-[var(--accent)]" />
              <p className="type-body">
                {t(lang, 'Loading apps from device...', 'Đang tải danh sách ứng dụng...')}
              </p>
            </div>
          ) : !activeDevice ? (
            <div className="flex-1 flex flex-col items-center justify-center text-center max-w-[420px] mx-auto gap-2">
              <Smartphone size={36} strokeWidth={1.6} className="text-[var(--text-muted)] mb-1" />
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
              <SelectionBar onRequestDryRun={onRequestDryRun} />
            </>
          )}
        </div>
      </div>

      {/* Subtle Inspector Resize Handle (docked mode only — zero re-render drag) */}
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
            className="apple-scrim fixed inset-0 top-[52px] z-30"
          />
        )}
      </AnimatePresence>

      {/* Right Inspector (Docked Resizable Panel or Narrow Responsive Drawer) */}
      <AnimatePresence initial={false}>
        {inspectorOpen && (
          <PackageInspector
            key="inspector"
            asideRef={inspectorAsideRef}
            width={effectiveInspectorWidth}
            isDrawer={isNarrowDrawer}
            onRequestDryRun={onRequestDryRun}
          />
        )}
      </AnimatePresence>
    </div>
  );
}
