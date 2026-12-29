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
  History,
  Loader2,
  PanelRightClose,
  PanelRightOpen,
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
  UAD_NG_NOTICE_EN,
  UAD_NG_NOTICE_VI,
} from '../lib/i18n';
import { INSTANT_TRANSITION, SPRING_GENTLE } from '../lib/motion';
import {
  clampInspectorWidth,
  DEFAULT_INSPECTOR_WIDTH,
  useAppStore,
} from '../store/useAppStore';
import type { ActionItemInput, ClassificationTier } from '../types/ipc';
import {
  AppleButton,
  AppleCheckbox,
  AppleIconButton,
  AppleSearchField,
  SegmentedControl,
} from '../components/AppleControls';
import { FilterPopover } from '../components/FilterPopover';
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
  const detailsCache = useAppStore((s) => s.detailsCache);
  const iconStates = useAppStore((s) => s.iconStates);
  const searchQuery = useAppStore((s) => s.searchQuery);
  const setSearchQuery = useAppStore((s) => s.setSearchQuery);
  const categoryFilter = useAppStore((s) => s.categoryFilter);
  const setCategoryFilter = useAppStore((s) => s.setCategoryFilter);
  const originFilter = useAppStore((s) => s.originFilter);
  const statusFilter = useAppStore((s) => s.statusFilter);
  const tierFilters = useAppStore((s) => s.tierFilters);
  const sortCol = useAppStore((s) => s.sortCol);
  const sortAsc = useAppStore((s) => s.sortAsc);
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
  const setActiveUtilitySheet = useAppStore((s) => s.setActiveUtilitySheet);
  const unresolvedJournalCount = useAppStore((s) => s.unresolvedJournalCount);
  const includeCommunitySafeToClean = useAppStore((s) => s.includeCommunitySafeToClean);

  const [gplConsent, setGplConsent] = useState(false);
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

  const effectiveInspectorWidth = useMemo(() => {
    if (isNarrowDrawer) return Math.min(inspectorWidth, Math.max(300, viewportWidth - 40));
    const maxAllowed = Math.max(300, Math.min(480, viewportWidth - 196 - 460));
    return Math.min(inspectorWidth, maxAllowed);
  }, [inspectorWidth, viewportWidth, isNarrowDrawer]);

  // Zero-React-re-render drag for resizing the Inspector smoothly
  const handleStartInspectorResize = useCallback(
    (e: ReactMouseEvent<HTMLDivElement>) => {
      e.preventDefault();
      const startX = e.clientX;
      const startWidth = effectiveInspectorWidth;
      const maxAllowed = Math.max(300, Math.min(480, window.innerWidth - 196 - 460));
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
  const showOtaDriftStrip =
    Boolean(activeDevice) &&
    !loadingPackages &&
    otaDriftItems.length > 0 &&
    !otaDriftDismissed;

  // Listen for native Ctrl+K / Ctrl+F search focus shortcut
  useEffect(() => {
    const onFocusSearch = () => {
      searchInputRef.current?.focus();
      searchInputRef.current?.select();
    };
    window.addEventListener('appdock:focus-search', onFocusSearch);
    return () => window.removeEventListener('appdock:focus-search', onFocusSearch);
  }, []);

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
            getApkBytes(a.packageId) - getApkBytes(b.packageId) ||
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
    searchIndex,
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

  const launcherLabel =
    launcherCount > 0
      ? `${t(lang, 'Home Screen', 'Màn hình chính')} (${launcherCount})`
      : t(lang, 'Home Screen', 'Màn hình chính');
  const safeLabel =
    safeToCleanCount > 0
      ? `${t(lang, 'Safe to Clean', 'Nên dọn')} (${safeToCleanCount})`
      : t(lang, 'Safe to Clean', 'Nên dọn');

  const hasRecoveryNotice = counts.uninstalledForUser > 0 || unresolvedJournalCount > 0;

  return (
    <div className="relative flex-1 min-w-0 h-full flex overflow-hidden bg-[var(--bg-canvas)]">
      {/* Main Workspace Column */}
      <div className="flex-1 min-w-0 h-full flex flex-col overflow-hidden">
        {/* Top Precision Header + Toolbar Container (edge-to-edge separation from table) */}
        <div className="shrink-0 px-5 pt-4 pb-3 border-b border-[var(--hairline)]">
          {/* Row 1: Page Header + 2 Borderless Icon Utilities */}
          <div className="flex items-center justify-between gap-3">
            <div className="flex items-baseline gap-2.5 min-w-0">
              <h1 className="type-large-title text-[var(--text-primary)] shrink-0">
                {t(lang, 'Apps', 'Ứng dụng')}
              </h1>
              <span className="type-footnote text-[var(--text-muted)] tabular-nums truncate">
                {counts.total} {t(lang, 'total', 'tổng')} · {counts.user}{' '}
                {t(lang, 'installed', 'cài thêm')} · {counts.system + counts.updatedSystem}{' '}
                {t(lang, 'system', 'hệ thống')}
              </span>
            </div>

            <div className="flex items-center gap-1 shrink-0">
              <AppleIconButton
                aria-label={t(lang, 'Recovery & History', 'Khôi phục & Hoàn tác')}
                aria-keyshortcuts="Control+H"
                title={t(
                  lang,
                  'Recovery & Undo - restore removed system apps or undo recent changes (Ctrl+H)',
                  'Khôi phục & Hoàn tác - khôi phục app hệ thống đã gỡ hoặc hoàn tác thay đổi gần đây (Ctrl+H)',
                )}
                onClick={() => {
                  setActiveUtilitySheet('recovery');
                  void desktopApi.refreshHistory();
                }}
                className="relative"
              >
                <History size={16} strokeWidth={1.8} />
                {hasRecoveryNotice && (
                  <span
                    aria-hidden="true"
                    className="absolute top-1.5 right-1.5 w-[5.5px] h-[5.5px] rounded-full bg-[var(--accent-bright)]"
                  />
                )}
              </AppleIconButton>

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
                  <PanelRightClose size={16} strokeWidth={1.8} />
                ) : (
                  <PanelRightOpen size={16} strokeWidth={1.8} />
                )}
              </AppleIconButton>
            </div>
          </div>

          {/* Row 2: 3 Primary Segmented Tabs + Raycast Search (Ctrl+K) + Filter Popover */}
          <div className="mt-3 flex flex-wrap items-center gap-2">
            <SegmentedControl
              layoutId="apps-category-pill"
              ariaLabel={t(lang, 'Primary app views', 'Nhóm ứng dụng chính')}
              value={categoryFilter}
              onChange={setCategoryFilter}
              options={[
                { value: 'all', label: t(lang, 'All', 'Tất cả') },
                { value: 'launcher', label: launcherLabel },
                { value: 'safeToClean', label: safeLabel },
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
              className="flex-1 min-w-[160px]"
            />

            <FilterPopover
              disabledCount={counts.disabled}
              removedCount={counts.uninstalledForUser}
            />
          </div>

          {/* Re-enabled Apps Alert Strip */}
          <AnimatePresence>
            {showOtaDriftStrip && (
              <motion.section
                key="ota-drift-banner"
                aria-label={t(lang, 'Re-enabled Apps Alert', 'Ứng dụng từng tắt vừa tự bật lại')}
                initial={reduced ? false : { opacity: 0, y: -4 }}
                animate={{ opacity: 1, y: 0 }}
                exit={reduced ? undefined : { opacity: 0, y: -4 }}
                transition={reduced ? INSTANT_TRANSITION : SPRING_GENTLE}
                className="mt-2.5 rounded-[var(--radius-panel)] bg-[var(--warning-soft)] border border-[color-mix(in_srgb,var(--warning)_28%,transparent)] px-3 py-2 flex flex-wrap items-center justify-between gap-2"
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

          {/* Optional Community App Descriptions (UAD-NG) Flat Inline Strip */}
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
                className="mt-2.5 rounded-[var(--radius-panel)] bg-[var(--bg-elevated)] border border-[var(--border)] px-3.5 py-2.5 flex flex-col gap-2"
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

        {/* Edge-to-Edge Precision Table / Loading / Empty State */}
        <div className="flex-1 min-h-0 flex flex-col">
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
              <div className="px-4 pb-3 shrink-0 empty:hidden">
                <SelectionBar
                  onRequestDryRun={onRequestDryRun}
                  eligibleSafeIds={eligibleSafeIds}
                  communityRecommendedCount={communityRecommendedCount}
                />
              </div>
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
            className="apple-scrim fixed inset-0 top-[var(--titlebar-h)] z-30"
          />
        )}
      </AnimatePresence>

      {/* Right Inspector */}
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
  );
}
