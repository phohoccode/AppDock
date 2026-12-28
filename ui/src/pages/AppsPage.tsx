import { useEffect, useMemo, useRef } from 'react';
import {
  Bookmark,
  Check,
  Loader2,
  PanelRightClose,
  PanelRightOpen,
  Search,
  SlidersHorizontal,
  Smartphone,
  X,
} from 'lucide-react';
import { AnimatePresence, motion } from 'motion/react';
import { desktopApi } from '../api/tauri';
import { t, tierLabel } from '../lib/i18n';
import { INSTANT_TRANSITION, SPRING_GENTLE } from '../lib/motion';
import { useAppStore } from '../store/useAppStore';
import type { ActionItemInput, CategoryFilter, ClassificationTier } from '../types/ipc';
import { AppleButton, Kbd, SegmentedControl } from '../components/AppleControls';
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
  const selectAllSafeRecommended = useAppStore((s) => s.selectAllSafeRecommended);
  const reduced = useAppStore((s) => s.reducedEffects);

  const searchInputRef = useRef<HTMLInputElement>(null);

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
    () =>
      rows.filter(
        (r) => !r.safetyLocked && r.tier === 'recommended' && r.state === 'enabled',
      ).length,
    [rows],
  );

  const filteredRows = useMemo(() => {
    const q = searchQuery.trim().toLowerCase();
    const list = rows.filter((r) => {
      let catOk = true;
      if (categoryFilter === 'safeToClean') {
        catOk = !r.safetyLocked && r.tier === 'recommended' && r.state === 'enabled';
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
      if (!q) return true;
      return (
        r.packageId.toLowerCase().includes(q) ||
        r.friendlyName.toLowerCase().includes(q) ||
        r.summaryEn.toLowerCase().includes(q) ||
        r.summaryVi.toLowerCase().includes(q)
      );
    });

    list.sort((a, b) => {
      let ord = 0;
      if (sortCol === 'packageId') ord = a.packageId.localeCompare(b.packageId);
      else if (sortCol === 'state')
        ord = STATE_RANK[a.state] - STATE_RANK[b.state] || a.packageId.localeCompare(b.packageId);
      else ord = TIER_RANK[a.tier] - TIER_RANK[b.tier] || a.packageId.localeCompare(b.packageId);
      return sortAsc ? ord : -ord;
    });

    return list;
  }, [rows, searchQuery, categoryFilter, tierFilters, sortCol, sortAsc]);

  const segVal: CategoryFilter =
    categoryFilter === 'uninstalledForUser' ? 'all' : categoryFilter;
  const safeLabel =
    safeToCleanCount > 0
      ? `${t(lang, 'Safe to Clean', 'Nên dọn')} (${safeToCleanCount})`
      : t(lang, 'Safe to Clean', 'Nên dọn');

  return (
    <div className="flex-1 min-w-0 h-full flex overflow-hidden">
      {/* Main Table Column */}
      <div className="flex-1 min-w-0 h-full flex flex-col px-5 py-4 overflow-hidden">
        {/* Page Header */}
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
              disabled={!activeDevice || loadingPackages}
              icon={<Bookmark size={14} className="text-[var(--text-muted)]" />}
              title={t(
                lang,
                'Save which apps are enabled or removed (does not back up app data).',
                'Lưu danh sách trạng thái bật/tắt/gỡ ứng dụng (không sao lưu dữ liệu trong app).',
              )}
              onClick={() => void desktopApi.captureSnapshot('Saved state')}
            >
              {t(lang, 'Save State', 'Lưu trạng thái')}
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
              {inspectorOpen ? t(lang, 'Hide Info', 'Ẩn chi tiết') : t(lang, 'Show Info', 'Xem chi tiết')}
            </AppleButton>
          </div>
        </div>

        {/* Segmented Control + Search + Filters */}
        <div className="mt-3 flex flex-wrap items-center gap-2.5 shrink-0">
          <SegmentedControl
            layoutId="apps-category-pill"
            ariaLabel={t(lang, 'Filter apps by category', 'Lọc ứng dụng theo nhóm')}
            value={segVal}
            onChange={setCategoryFilter}
            options={[
              { value: 'all', label: t(lang, 'All', 'Tất cả') },
              { value: 'safeToClean', label: safeLabel },
              { value: 'user', label: t(lang, 'User', 'Người dùng') },
              { value: 'system', label: t(lang, 'System', 'Hệ thống') },
              { value: 'disabled', label: t(lang, 'Disabled', 'Đã tắt') },
            ]}
          />

          {/* Search input (34px exact height, concentric 8px radius, Ctrl K hint) */}
          <div className="h-[34px] flex-1 min-w-[180px] max-w-[276px] flex items-center gap-2 px-2.5 rounded-[var(--radius-control)] bg-[var(--bg-card)] border border-[var(--border)] shadow-[var(--shadow-card)] focus-within:border-[var(--accent)] transition-colors">
            <Search size={14} className="text-[var(--text-muted)] shrink-0" />
            <input
              ref={searchInputRef}
              type="text"
              value={searchQuery}
              onChange={(e) => setSearchQuery(e.target.value)}
              placeholder={t(lang, 'Search apps...', 'Tìm ứng dụng...')}
              aria-label={t(lang, 'Search apps', 'Tìm ứng dụng')}
              aria-keyshortcuts="Control+K"
              className="w-full bg-transparent text-[13.5px] text-[var(--text-primary)] placeholder:text-[var(--text-muted)] focus:outline-none"
            />
            {searchQuery ? (
              <button
                type="button"
                aria-label={t(lang, 'Clear search', 'Xóa tìm kiếm')}
                onClick={() => setSearchQuery('')}
                className="text-[var(--text-muted)] hover:text-[var(--text-primary)] cursor-pointer p-0.5"
              >
                <X size={13} />
              </button>
            ) : (
              <Kbd>Ctrl K</Kbd>
            )}
          </div>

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
                    .filter((r) => !r.safetyLocked && r.tier === 'recommended' && r.state === 'enabled')
                    .map((r) => r.packageId),
                )
              }
            >
              {t(lang, 'Select All Safe', 'Chọn tất cả mục an toàn')}
            </AppleButton>
          )}
        </div>

        {/* Collapsible Safety Tier Filter Bar (GPU opacity/transform only, no height thrash) */}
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
                <label key={tier} className="inline-flex items-center gap-1.5 cursor-pointer">
                  <input
                    type="checkbox"
                    checked={tierFilters[tier]}
                    onChange={() => toggleTierFilter(tier)}
                    className="w-3.5 h-3.5 rounded accent-[var(--accent)] cursor-pointer"
                  />
                  <span className="text-[var(--text-primary)]">{tierLabel(tier, lang)}</span>
                </label>
              ))}
              <span className="h-4 w-px bg-[var(--border)]" />
              <button
                type="button"
                onClick={() =>
                  setCategoryFilter(
                    categoryFilter === 'uninstalledForUser' ? 'all' : 'uninstalledForUser',
                  )
                }
                className={`px-2 py-0.5 rounded-[var(--radius-badge)] type-footnote font-semibold cursor-pointer transition-colors ${
                  categoryFilter === 'uninstalledForUser'
                    ? 'bg-[var(--accent-soft)] text-[var(--accent)]'
                    : 'text-[var(--text-muted)] hover:text-[var(--text-primary)]'
                }`}
              >
                {t(lang, 'Removed', 'Đã gỡ')} ({counts.uninstalledForUser})
              </button>
            </motion.div>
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

      {/* Right Inspector (GPU transform slide-in/out without width thrashing) */}
      <AnimatePresence initial={false}>
        {inspectorOpen && <PackageInspector key="inspector" onRequestDryRun={onRequestDryRun} />}
      </AnimatePresence>
    </div>
  );
}
