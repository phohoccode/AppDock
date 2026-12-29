import {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  type KeyboardEvent,
} from 'react';
import { useVirtualizer } from '@tanstack/react-virtual';
import {
  ArrowDown,
  ArrowUp,
  Ban,
  Copy,
  Download,
  Lock,
  Play,
  RotateCcw,
  Square,
  Trash2,
} from 'lucide-react';
import { desktopApi } from '../api/tauri';
import {
  formatBytes,
  isCommunityRecommended,
  rowTierLabel,
  rowTierTooltip,
  shortOriginLabel,
  stateLabel,
  t,
} from '../lib/i18n';
import { useAppStore } from '../store/useAppStore';
import type {
  ActionItemInput,
  ClassificationTier,
  PackageRowDto,
  SortColumn,
} from '../types/ipc';
import { AppIcon } from './AppIcon';
import { AppleCheckbox, PillBadge } from './AppleControls';
import { ContextMenu, type ContextMenuItem } from './ContextMenu';

export function tierTone(tier: ClassificationTier) {
  switch (tier) {
    case 'recommended':
      return 'success' as const;
    case 'optional':
      return 'accent' as const;
    case 'advanced':
      return 'warning' as const;
    case 'expert':
      return 'expert' as const;
    case 'unsafe':
      return 'danger' as const;
    case 'unknown':
      return 'neutral' as const;
  }
}

export function rowBadgeTone(row: Pick<PackageRowDto, 'tier' | 'safetyLocked' | 'sourceKind' | 'confidence'>) {
  if (row.safetyLocked) return 'danger' as const;
  if (isCommunityRecommended(row)) return 'accent' as const;
  return tierTone(row.tier);
}

export function PackageTable({
  rows,
  onRequestDryRun,
}: {
  rows: PackageRowDto[];
  onRequestDryRun: (items: ActionItemInput[]) => void;
}) {
  const lang = useAppStore((s) => s.lang);
  const sortCol = useAppStore((s) => s.sortCol);
  const sortAsc = useAppStore((s) => s.sortAsc);
  const toggleSort = useAppStore((s) => s.toggleSort);
  const selectedPackages = useAppStore((s) => s.selectedPackages);
  const toggleSelectPackage = useAppStore((s) => s.toggleSelectPackage);
  const selectVisibleEligible = useAppStore((s) => s.selectVisibleEligible);
  const clearSelection = useAppStore((s) => s.clearSelection);
  const focusedPackage = useAppStore((s) => s.focusedPackage);
  const setFocusedPackage = useAppStore((s) => s.setFocusedPackage);
  const iconStates = useAppStore((s) => s.iconStates);
  const detailsCache = useAppStore((s) => s.detailsCache);
  const activeViewGen = useAppStore((s) => s.activeViewGen);
  const batchRunning = useAppStore((s) => s.batchProgress.running);
  const loadingPackages = useAppStore((s) => s.loadingPackages);
  const dryRunLoading = useAppStore((s) => s.dryRunLoading);
  const pushToast = useAppStore((s) => s.pushToast);

  const tableRootRef = useRef<HTMLDivElement>(null);
  const parentRef = useRef<HTMLDivElement>(null);
  const requestedSetRef = useRef<Set<string>>(new Set());
  const [showApkSize, setShowApkSize] = useState(true);

  const [ctxMenu, setCtxMenu] = useState<{
    x: number;
    y: number;
    packageId: string;
    viewGen: number;
  } | null>(null);

  // Auto-hide APK Size column only on very narrow table containers (< 520px)
  useEffect(() => {
    const el = tableRootRef.current;
    if (!el || typeof ResizeObserver === 'undefined') return;
    const ro = new ResizeObserver((entries) => {
      const w = entries[0]?.contentRect.width;
      if (w && w > 0) setShowApkSize(w >= 520);
    });
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  const gridTemplate = showApkSize
    ? '36px minmax(180px,1fr) 84px 92px 128px'
    : '36px minmax(180px,1fr) 92px 128px';

  // Reset icon queue & close context menu whenever device/user view generation changes
  useEffect(() => {
    requestedSetRef.current.clear();
    setCtxMenu(null);
  }, [activeViewGen]);

  const virtualizer = useVirtualizer({
    count: rows.length,
    getScrollElement: () => parentRef.current,
    estimateSize: () => 40,
    overscan: 10,
  });

  const virtualItems = virtualizer.getVirtualItems();

  // Lazily queue real APK icon & stat size extraction for visible rows
  useEffect(() => {
    for (const v of virtualItems) {
      const row = rows[v.index];
      if (!row || !row.baseApkPath) continue;
      if (iconStates[row.packageId] || requestedSetRef.current.has(row.packageId)) continue;
      requestedSetRef.current.add(row.packageId);
      void desktopApi.requestPackageIcon(row.packageId, row.baseApkPath, false);
    }
  }, [virtualItems, rows, iconStates]);

  const sortIcon = (col: SortColumn) => {
    if (sortCol !== col) return null;
    return sortAsc ? (
      <ArrowUp size={12} strokeWidth={2.2} />
    ) : (
      <ArrowDown size={12} strokeWidth={2.2} />
    );
  };

  const totalHeight = virtualizer.getTotalSize();

  const headerBtn =
    'inline-flex items-center gap-1 py-0.5 text-[11px] font-semibold uppercase tracking-[0.04em] leading-[1.35] cursor-pointer transition-colors duration-100 hover:text-[var(--text-primary)] truncate';

  const handleTableKeyDown = useCallback(
    (e: KeyboardEvent<HTMLDivElement>) => {
      if (rows.length === 0) return;
      const curIdx = rows.findIndex((r) => r.packageId === focusedPackage);

      if (e.key === 'ArrowDown') {
        e.preventDefault();
        const nextIdx = curIdx < 0 ? 0 : Math.min(rows.length - 1, curIdx + 1);
        const nextRow = rows[nextIdx];
        if (nextRow) {
          setFocusedPackage(nextRow.packageId);
          virtualizer.scrollToIndex(nextIdx, { align: 'auto' });
        }
      } else if (e.key === 'ArrowUp') {
        e.preventDefault();
        const nextIdx = curIdx <= 0 ? 0 : curIdx - 1;
        const nextRow = rows[nextIdx];
        if (nextRow) {
          setFocusedPackage(nextRow.packageId);
          virtualizer.scrollToIndex(nextIdx, { align: 'auto' });
        }
      } else if (e.key === ' ' && curIdx >= 0) {
        const cur = rows[curIdx];
        if (cur && !cur.safetyLocked) {
          e.preventDefault();
          toggleSelectPackage(cur.packageId);
        }
      } else if (e.key === 'Enter' && curIdx >= 0) {
        const cur = rows[curIdx];
        if (cur) {
          e.preventDefault();
          setFocusedPackage(cur.packageId, true);
        }
      } else if (e.key === 'Escape' && Object.keys(selectedPackages).length > 0) {
        e.preventDefault();
        clearSelection();
      }
    },
    [
      rows,
      focusedPackage,
      setFocusedPackage,
      virtualizer,
      toggleSelectPackage,
      selectedPackages,
      clearSelection,
    ],
  );

  // Resolve active context menu target against live rows + activeViewGen
  const ctxRow =
    ctxMenu && ctxMenu.viewGen === activeViewGen
      ? rows.find((r) => r.packageId === ctxMenu.packageId) ?? null
      : null;

  const busy = batchRunning || loadingPackages || dryRunLoading;
  const anyHasLauncher = useMemo(() => rows.some((r) => Boolean(r.hasLauncher)), [rows]);

  const ctxItems: ContextMenuItem[] = useMemo(() => {
    if (!ctxRow) return [];
    const lockedOrBusy = ctxRow.safetyLocked || busy;
    const lockTitle = ctxRow.safetyLocked
      ? (ctxRow.lockReason ??
        t(lang, 'Protected to prevent device issues', 'Được bảo vệ để tránh lỗi máy'))
      : undefined;
    const canOpen = !anyHasLauncher || Boolean(ctxRow.hasLauncher);
    const list: ContextMenuItem[] = [
      {
        id: 'copy-id',
        label: t(lang, 'Copy App ID', 'Sao chép mã ứng dụng'),
        icon: <Copy size={14} className="text-[var(--text-muted)]" />,
        onSelect: () => {
          void (async () => {
            try {
              if (!navigator.clipboard?.writeText) {
                throw new Error('Clipboard API unavailable');
              }
              await navigator.clipboard.writeText(ctxRow.packageId);
              pushToast({
                level: 'info',
                en: `Copied ${ctxRow.packageId}`,
                vi: `Đã sao chép ${ctxRow.packageId}`,
              });
            } catch {
              pushToast({
                level: 'error',
                en: `Could not copy ${ctxRow.packageId} to clipboard.`,
                vi: `Không thể sao chép ${ctxRow.packageId} vào bộ nhớ tạm.`,
              });
            }
          })();
        },
      },
    ];

    if (ctxRow.state === 'enabled') {
      list.push({
        id: 'disable',
        label: t(lang, 'Disable App...', 'Tắt ứng dụng...'),
        icon: <Ban size={14} className="text-[var(--text-muted)]" />,
        disabled: lockedOrBusy,
        title: lockTitle,
        dividerBefore: true,
        onSelect: () => onRequestDryRun([{ packageId: ctxRow.packageId, action: 'disable' }]),
      });
      list.push({
        id: 'remove',
        label: t(lang, 'Remove App...', 'Gỡ bỏ ứng dụng...'),
        icon: <Trash2 size={14} />,
        danger: true,
        disabled: lockedOrBusy,
        title: lockTitle,
        onSelect: () => onRequestDryRun([{ packageId: ctxRow.packageId, action: 'remove' }]),
      });
    } else if (ctxRow.state === 'disabled') {
      list.push({
        id: 'enable',
        label: t(lang, 'Enable App...', 'Bật lại ứng dụng...'),
        icon: <Play size={14} className="text-[var(--text-muted)]" />,
        disabled: busy,
        dividerBefore: true,
        onSelect: () => onRequestDryRun([{ packageId: ctxRow.packageId, action: 'enable' }]),
      });
      list.push({
        id: 'remove',
        label: t(lang, 'Remove App...', 'Gỡ bỏ ứng dụng...'),
        icon: <Trash2 size={14} />,
        danger: true,
        disabled: lockedOrBusy,
        title: lockTitle,
        onSelect: () => onRequestDryRun([{ packageId: ctxRow.packageId, action: 'remove' }]),
      });
    } else if (ctxRow.origin !== 'user') {
      list.push({
        id: 'restore',
        label: t(lang, 'Restore System App...', 'Khôi phục ứng dụng hệ thống...'),
        icon: <RotateCcw size={14} className="text-[var(--text-muted)]" />,
        disabled: busy,
        dividerBefore: true,
        onSelect: () => onRequestDryRun([{ packageId: ctxRow.packageId, action: 'restore' }]),
      });
    }

    if (ctxRow.state !== 'uninstalledForUser') {
      let hasRunSection = false;
      if (ctxRow.state === 'enabled') {
        if (canOpen) {
          list.push({
            id: 'open',
            label: t(lang, 'Open App', 'Mở ứng dụng'),
            icon: <Play size={14} className="text-[var(--text-muted)]" />,
            disabled: busy,
            dividerBefore: true,
            onSelect: () => void desktopApi.launchPackage(ctxRow.packageId),
          });
          hasRunSection = true;
        }
        list.push({
          id: 'force-stop',
          label: t(lang, 'Force Stop', 'Buộc dừng'),
          icon: <Square size={13} className="text-[var(--text-muted)]" />,
          disabled: busy,
          dividerBefore: !hasRunSection,
          onSelect: () => void desktopApi.forceStopPackage(ctxRow.packageId),
        });
        hasRunSection = true;
      }
      list.push({
        id: 'export-apk',
        label: t(lang, 'Export APK...', 'Xuất tệp APK...'),
        icon: <Download size={14} className="text-[var(--text-muted)]" />,
        disabled: busy,
        dividerBefore: !hasRunSection,
        onSelect: () => {
          void desktopApi
            .pickFolder()
            .then((dir) => {
              if (dir) {
                return desktopApi.exportPackageApk({
                  packageId: ctxRow.packageId,
                  destDir: dir,
                  splitFolder: false,
                });
              }
              return undefined;
            })
            .catch((e) => pushToast({ level: 'error', en: String(e), vi: String(e) }));
        },
      });
    }

    return list;
  }, [ctxRow, anyHasLauncher, busy, lang, onRequestDryRun, pushToast]);

  const selectableIds = useMemo(
    () => rows.filter((r) => !r.safetyLocked && r.tier !== 'unsafe').map((r) => r.packageId),
    [rows],
  );
  const totalSelectedCount = Object.keys(selectedPackages).length;
  const selectedVisibleCount = useMemo(
    () => selectableIds.reduce((n, id) => (selectedPackages[id] ? n + 1 : n), 0),
    [selectableIds, selectedPackages],
  );
  const allVisibleSelected =
    selectableIds.length > 0 && selectedVisibleCount === selectableIds.length;
  const someSelected = !allVisibleSelected && totalSelectedCount > 0;

  const handleToggleSelectAll = () => {
    if (allVisibleSelected || someSelected) {
      clearSelection();
    } else if (selectableIds.length > 0) {
      selectVisibleEligible(selectableIds);
    }
  };

  return (
    <div
      ref={tableRootRef}
      onKeyDown={handleTableKeyDown}
      className="flex-1 min-h-0 flex flex-col bg-[var(--bg-canvas)] overflow-hidden"
    >
      {/* Sticky Linear-Grade 4-Column Header */}
      <div
        style={{ gridTemplateColumns: gridTemplate }}
        className="h-[30px] shrink-0 grid items-center px-3 border-b border-[var(--border)] bg-[var(--bg-canvas)] select-none"
      >
        <div className="flex items-center justify-center">
          <AppleCheckbox
            size="sm"
            checked={allVisibleSelected}
            indeterminate={someSelected}
            disabled={selectableIds.length === 0 && totalSelectedCount === 0}
            ariaLabel={
              allVisibleSelected || someSelected
                ? t(
                    lang,
                    `Clear all selected apps (${totalSelectedCount})`,
                    `Bỏ chọn tất cả (${totalSelectedCount} đã chọn)`,
                  )
                : t(
                    lang,
                    `Select all ${selectableIds.length} eligible apps (skips Protected & Unsafe)`,
                    `Chọn tất cả ${selectableIds.length} ứng dụng đang hiển thị (bỏ qua app Được bảo vệ & Không an toàn)`,
                  )
            }
            title={
              allVisibleSelected || someSelected
                ? t(
                    lang,
                    `Clear selection (${totalSelectedCount} selected)`,
                    `Bỏ chọn tất cả (${totalSelectedCount} đã chọn)`,
                  )
                : t(
                    lang,
                    `Select all ${selectableIds.length} visible apps (automatically skips Protected & Unsafe)`,
                    `Chọn tất cả ${selectableIds.length} ứng dụng đang hiển thị (tự bỏ qua app Được bảo vệ & Không an toàn)`,
                  )
            }
            onChange={handleToggleSelectAll}
          />
        </div>
        <div className="px-2 flex items-center min-w-0">
          <button
            type="button"
            onClick={() => toggleSort('packageId')}
            className={`${headerBtn} ${
              sortCol === 'packageId' ? 'text-[var(--text-primary)]' : 'text-[var(--text-muted)]'
            }`}
          >
            {sortIcon('packageId')}
            <span>{t(lang, 'Application', 'Ứng dụng')}</span>
          </button>
        </div>

        {showApkSize && (
          <div className="px-2 flex items-center justify-end min-w-0">
            <button
              type="button"
              onClick={() => toggleSort('apkSize')}
              className={`${headerBtn} ${
                sortCol === 'apkSize' ? 'text-[var(--text-primary)]' : 'text-[var(--text-muted)]'
              }`}
            >
              {sortIcon('apkSize')}
              <span>{t(lang, 'APK Size', 'Tệp APK')}</span>
            </button>
          </div>
        )}

        <div className="px-2 flex items-center min-w-0">
          <button
            type="button"
            onClick={() => toggleSort('state')}
            className={`${headerBtn} ${
              sortCol === 'state' ? 'text-[var(--text-primary)]' : 'text-[var(--text-muted)]'
            }`}
          >
            {sortIcon('state')}
            <span>{t(lang, 'Status', 'Trạng thái')}</span>
          </button>
        </div>

        <div className="px-2 flex items-center min-w-0">
          <button
            type="button"
            onClick={() => toggleSort('tier')}
            className={`${headerBtn} ${
              sortCol === 'tier' ? 'text-[var(--text-primary)]' : 'text-[var(--text-muted)]'
            }`}
          >
            {sortIcon('tier')}
            <span>{t(lang, 'Safety', 'Đánh giá')}</span>
          </button>
        </div>
      </div>

      {/* Virtualized Scroll Body — Flat Precision Rows (zero zebra stripes, zero row animations) */}
      <div
        ref={parentRef}
        role="grid"
        aria-label={t(lang, 'Installed applications', 'Danh sách ứng dụng')}
        tabIndex={0}
        className="scroll-viewport flex-1 min-h-0 overflow-y-auto overflow-x-hidden focus:outline-none"
      >
        {rows.length === 0 ? (
          <div className="h-full flex items-center justify-center p-8 type-body text-[var(--text-muted)]">
            {t(lang, 'No matching apps found.', 'Không tìm thấy ứng dụng phù hợp.')}
          </div>
        ) : (
          <div style={{ height: totalHeight, position: 'relative', width: '100%' }}>
            {virtualItems.map((vRow) => {
              const row = rows[vRow.index];
              const isFocused = focusedPackage === row.packageId;
              const isSelected = Boolean(selectedPackages[row.packageId]);
              const iconInfo = iconStates[row.packageId];
              const det = detailsCache[row.packageId];
              const apkBytes = det?.totalApkSizeBytes ?? iconInfo?.sizeBytes ?? row.apkSizeBytes ?? null;
              const statusDotCls =
                row.state === 'enabled'
                  ? 'bg-[var(--success)]'
                  : row.state === 'disabled'
                    ? 'bg-[var(--text-tertiary)]'
                    : 'bg-[var(--danger)]';
              const statusTextCls =
                row.state === 'enabled'
                  ? 'text-[var(--text-secondary)]'
                  : row.state === 'disabled'
                    ? 'text-[var(--text-muted)]'
                    : 'text-[var(--danger)]';
              const badgeTone = rowBadgeTone(row);
              const safetyDotCls =
                badgeTone === 'success'
                  ? 'bg-[var(--recommended)]'
                  : badgeTone === 'danger'
                    ? 'bg-[var(--protected)]'
                    : badgeTone === 'accent'
                      ? 'bg-[var(--accent-bright)]'
                      : badgeTone === 'warning' || badgeTone === 'expert'
                        ? 'bg-[var(--warning)]'
                        : 'bg-[var(--text-tertiary)]';
              const safetyTextCls =
                badgeTone === 'success'
                  ? 'text-[var(--recommended)]'
                  : badgeTone === 'danger'
                    ? 'text-[var(--protected)]'
                    : badgeTone === 'accent'
                      ? 'text-[var(--accent-text)]'
                      : badgeTone === 'warning' || badgeTone === 'expert'
                        ? 'text-[var(--warning)]'
                        : 'text-[var(--text-muted)]';

              return (
                <div
                  key={row.packageId}
                  role="row"
                  aria-selected={isFocused}
                  tabIndex={isFocused ? 0 : -1}
                  onClick={() => setFocusedPackage(row.packageId, true)}
                  onContextMenu={(e) => {
                    e.preventDefault();
                    setFocusedPackage(row.packageId);
                    setCtxMenu({
                      x: e.clientX,
                      y: e.clientY,
                      packageId: row.packageId,
                      viewGen: activeViewGen,
                    });
                  }}
                  onKeyDown={(e) => {
                    if (e.key === 'Enter') {
                      e.preventDefault();
                      setFocusedPackage(row.packageId, true);
                    }
                  }}
                  style={{
                    position: 'absolute',
                    top: 0,
                    left: 0,
                    width: '100%',
                    height: vRow.size,
                    transform: `translateY(${vRow.start}px)`,
                    gridTemplateColumns: gridTemplate,
                  }}
                  className={`grid items-center px-3 border-b border-[var(--hairline)] cursor-pointer transition-colors duration-100 ${
                    isFocused
                      ? 'bg-[var(--bg-row-selected)] shadow-[inset_2px_0_0_var(--accent-bright)]'
                      : isSelected
                        ? 'bg-[var(--accent-soft)]/55'
                        : 'bg-transparent hover:bg-[var(--bg-row-hover)]'
                  }`}
                >
                  {/* Selection Checkbox or Subtle Protection Lock */}
                  <div
                    className="flex items-center justify-center"
                    onClick={(e) => e.stopPropagation()}
                  >
                    {row.safetyLocked ? (
                      <span
                        title={
                          row.lockReason ??
                          t(lang, 'Essential system app', 'Ứng dụng quan trọng của máy')
                        }
                        className="w-[20px] h-[20px] rounded-[4px] bg-[var(--protected-soft)] text-[var(--protected)] inline-flex items-center justify-center"
                      >
                        <Lock size={11.5} strokeWidth={2} />
                      </span>
                    ) : (
                      <AppleCheckbox
                        size="sm"
                        ariaLabel={`${t(lang, 'Select', 'Chọn')} ${row.friendlyName}`}
                        checked={isSelected}
                        onChange={() => toggleSelectPackage(row.packageId)}
                      />
                    )}
                  </div>

                  {/* App Icon + Friendly Name + Monospace Package ID */}
                  <div className="px-2 flex items-center gap-2.5 min-w-0">
                    <AppIcon
                      packageId={row.packageId}
                      friendlyName={row.friendlyName}
                      origin={row.origin}
                      cacheKey={iconInfo?.status === 'ready' ? iconInfo.cacheKey : undefined}
                      size={28}
                    />
                    <div className="min-w-0 flex flex-col justify-center">
                      <span
                        title={row.friendlyName}
                        className={`text-[13.5px] font-medium leading-tight truncate ${
                          isFocused ? 'text-[var(--text-primary)] font-semibold' : 'text-[var(--text-primary)]'
                        }`}
                      >
                        {row.friendlyName}
                      </span>
                      <span
                        title={row.packageId}
                        className="text-[11px] text-[var(--text-muted)] leading-tight truncate mt-0.5"
                      >
                        <span className="font-mono-code text-[11px]">{row.packageId}</span>
                        <span className="mx-1 opacity-55">·</span>
                        <span>{shortOriginLabel(row.origin, lang)}</span>
                      </span>
                    </div>
                  </div>

                  {showApkSize && (
                    <div className="px-2 text-right font-mono-code text-[11.5px] text-[var(--text-muted)] tabular-nums truncate">
                      {apkBytes != null && apkBytes > 0 ? formatBytes(apkBytes) : '—'}
                    </div>
                  )}

                  {/* Semantic Status Dot + Label */}
                  <div className="px-2 flex items-center gap-1.5 min-w-0">
                    <span
                      aria-hidden="true"
                      className={`w-[5.5px] h-[5.5px] rounded-full shrink-0 ${statusDotCls}`}
                    />
                    <span className={`text-[12px] font-medium truncate ${statusTextCls}`}>
                      {stateLabel(row.state, lang)}
                    </span>
                  </div>

                  {/* Quiet Precision Safety Indicator (dot + semantic ink; zero noisy badge wall) */}
                  <div className="px-2 flex items-center min-w-0">
                    {row.safetyLocked ? (
                      <PillBadge
                        label={rowTierLabel(row, lang)}
                        tone="danger"
                        title={rowTierTooltip(row, lang)}
                      />
                    ) : (
                      <span
                        title={rowTierTooltip(row, lang)}
                        className={`inline-flex items-center gap-1.5 text-[12px] font-medium truncate ${safetyTextCls}`}
                      >
                        <span
                          aria-hidden="true"
                          className={`w-[5.5px] h-[5.5px] rounded-full shrink-0 ${safetyDotCls}`}
                        />
                        <span className="truncate">{rowTierLabel(row, lang)}</span>
                      </span>
                    )}
                  </div>
                </div>
              );
            })}
          </div>
        )}
      </div>

      {/* Right-Click Context Menu */}
      <ContextMenu
        open={Boolean(ctxRow)}
        x={ctxMenu?.x ?? 0}
        y={ctxMenu?.y ?? 0}
        ariaLabel={
          ctxRow
            ? `${t(lang, 'Actions for', 'Thao tác cho')} ${ctxRow.friendlyName}`
            : t(lang, 'App actions', 'Thao tác ứng dụng')
        }
        items={ctxItems}
        onClose={() => setCtxMenu(null)}
      />
    </div>
  );
}
