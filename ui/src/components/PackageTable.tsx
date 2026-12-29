import {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  type KeyboardEvent,
  type MouseEvent as ReactMouseEvent,
} from 'react';
import { useVirtualizer } from '@tanstack/react-virtual';
import {
  AlertTriangle,
  ArrowDown,
  ArrowUp,
  Ban,
  CheckCircle2,
  CircleDot,
  Copy,
  Download,
  HelpCircle,
  Lock,
  Play,
  RotateCcw,
  ShieldAlert,
  Square,
  Trash2,
} from 'lucide-react';
import { desktopApi } from '../api/tauri';
import { formatBytes, shortOriginLabel, stateLabel, t, tierLabel } from '../lib/i18n';
import { formatInstallerName, formatShortTimestamp } from '../lib/installers';
import {
  clampColumnWidth,
  DEFAULT_COLUMN_WIDTHS,
  useAppStore,
} from '../store/useAppStore';
import type {
  ActionItemInput,
  ClassificationTier,
  OptionalColumnId,
  PackageRowDto,
  ResizableColumnId,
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

export function TierGlyph({
  tier,
  locked,
  size = 11,
}: {
  tier: ClassificationTier;
  locked?: boolean;
  size?: number;
}) {
  if (locked || tier === 'unsafe') return <Lock size={size} strokeWidth={2.2} />;
  switch (tier) {
    case 'recommended':
      return <CheckCircle2 size={size} strokeWidth={2.2} />;
    case 'optional':
      return <CircleDot size={size} strokeWidth={2.2} />;
    case 'advanced':
      return <AlertTriangle size={size} strokeWidth={2.2} />;
    case 'expert':
      return <ShieldAlert size={size} strokeWidth={2.2} />;
    case 'unknown':
      return <HelpCircle size={size} strokeWidth={2.1} />;
  }
}

/** Priority order for hiding optional columns when the table container narrows. */
const OPTIONAL_COLUMN_ORDER: OptionalColumnId[] = [
  'apkSize',
  'type',
  'version',
  'installer',
  'firstInstall',
  'lastUpdate',
  'storage',
  'userData',
  'cache',
];

const OPTIONAL_HIDE_PRIORITY: OptionalColumnId[] = [
  'firstInstall',
  'installer',
  'lastUpdate',
  'version',
  'userData',
  'cache',
  'type',
  'storage',
  'apkSize',
];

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
  const clearSelection = useAppStore((s) => s.clearSelection);
  const focusedPackage = useAppStore((s) => s.focusedPackage);
  const setFocusedPackage = useAppStore((s) => s.setFocusedPackage);
  const iconStates = useAppStore((s) => s.iconStates);
  const detailsCache = useAppStore((s) => s.detailsCache);
  const activeViewGen = useAppStore((s) => s.activeViewGen);
  const batchRunning = useAppStore((s) => s.batchProgress.running);
  const loadingPackages = useAppStore((s) => s.loadingPackages);
  const dryRunLoading = useAppStore((s) => s.dryRunLoading);
  const storageOverview = useAppStore((s) => s.storageOverview);
  const visibleColumns = useAppStore((s) => s.visibleColumns);
  const columnWidths = useAppStore((s) => s.columnWidths);
  const setColumnWidth = useAppStore((s) => s.setColumnWidth);
  const tableDensity = useAppStore((s) => s.tableDensity);
  const pushToast = useAppStore((s) => s.pushToast);

  const tableRootRef = useRef<HTMLDivElement>(null);
  const parentRef = useRef<HTMLDivElement>(null);
  const requestedSetRef = useRef<Set<string>>(new Set());
  const [containerWidth, setContainerWidth] = useState<number>(960);
  const [draggingCol, setDraggingCol] = useState<ResizableColumnId | null>(null);

  const [ctxMenu, setCtxMenu] = useState<{
    x: number;
    y: number;
    packageId: string;
    viewGen: number;
  } | null>(null);

  // Track available table width for contextual responsive column hiding (zero overflow!)
  useEffect(() => {
    const el = tableRootRef.current;
    if (!el || typeof ResizeObserver === 'undefined') return;
    const ro = new ResizeObserver((entries) => {
      const w = entries[0]?.contentRect.width;
      if (w && w > 0) {
        setContainerWidth((prev) => (Math.abs(prev - w) >= 12 ? Math.round(w) : prev));
      }
    });
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  // Determine which optional columns fit comfortably without horizontal overflow
  const activeOptionalCols = useMemo(() => {
    const enabled = OPTIONAL_COLUMN_ORDER.filter((id) => visibleColumns[id]);
    const minAppWidth = 230;
    const fixedWidth = 40 + columnWidths.status + columnWidths.safety + 12;
    const result = [...enabled];
    const totalUsed = () =>
      fixedWidth +
      minAppWidth +
      result.reduce((acc, id) => acc + columnWidths[id], 0);

    for (const candidate of OPTIONAL_HIDE_PRIORITY) {
      if (totalUsed() <= containerWidth) break;
      const idx = result.indexOf(candidate);
      if (idx >= 0) result.splice(idx, 1);
    }
    return result;
  }, [visibleColumns, columnWidths, containerWidth]);

  // Grid template driven by CSS custom properties so column dragging mutates 0 React rows!
  const gridTemplate = useMemo(() => {
    const parts = ['40px', 'minmax(200px,1fr)'];
    for (const id of activeOptionalCols) {
      parts.push(`var(--col-${id}, ${columnWidths[id]}px)`);
    }
    parts.push(
      `var(--col-status, ${columnWidths.status}px)`,
      `var(--col-safety, ${columnWidths.safety}px)`,
    );
    return parts.join(' ');
  }, [activeOptionalCols, columnWidths]);

  const colCssVars = useMemo(() => {
    const style: Record<string, string> = {
      '--col-status': `${columnWidths.status}px`,
      '--col-safety': `${columnWidths.safety}px`,
    };
    for (const id of OPTIONAL_COLUMN_ORDER) {
      style[`--col-${id}`] = `${columnWidths[id]}px`;
    }
    return style as React.CSSProperties;
  }, [columnWidths]);

  const startColResize = useCallback(
    (col: ResizableColumnId, e: ReactMouseEvent<HTMLDivElement>) => {
      e.preventDefault();
      e.stopPropagation();
      const startX = e.clientX;
      const startWidth = columnWidths[col];
      let latestWidth = startWidth;
      setDraggingCol(col);
      document.body.classList.add('is-resizing-panels');

      const onMove = (ev: MouseEvent) => {
        if (!Number.isFinite(ev.clientX)) return;
        latestWidth = clampColumnWidth(startWidth + (ev.clientX - startX));
        tableRootRef.current?.style.setProperty(`--col-${col}`, `${latestWidth}px`);
      };

      const onUp = () => {
        window.removeEventListener('mousemove', onMove);
        window.removeEventListener('mouseup', onUp);
        document.body.classList.remove('is-resizing-panels');
        setDraggingCol(null);
        setColumnWidth(col, latestWidth);
      };

      window.addEventListener('mousemove', onMove);
      window.addEventListener('mouseup', onUp);
    },
    [columnWidths, setColumnWidth],
  );

  // Reset icon queue & close context menu whenever device/user view generation changes
  useEffect(() => {
    requestedSetRef.current.clear();
    setCtxMenu(null);
  }, [activeViewGen]);

  const rowHeight = tableDensity === 'compact' ? 40 : 48;
  const iconDim = tableDensity === 'compact' ? 26 : 32;

  const virtualizer = useVirtualizer({
    count: rows.length,
    getScrollElement: () => parentRef.current,
    estimateSize: () => rowHeight,
    overscan: 8,
  });

  // Re-measure when density changes without losing scroll position
  useEffect(() => {
    virtualizer.measure();
  }, [rowHeight, virtualizer]);

  const virtualItems = virtualizer.getVirtualItems();

  // Lazily queue real APK icon & stat size extraction for all visible rows
  // (Rust backend enforces bounded concurrency via Semaphore & cancels on device/user switch).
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
    return sortAsc ? <ArrowUp size={12} strokeWidth={2.2} /> : <ArrowDown size={12} strokeWidth={2.2} />;
  };

  const totalHeight = virtualizer.getTotalSize();

  const headerBtn =
    'inline-flex items-center gap-1 type-footnote font-semibold leading-none cursor-pointer transition-colors hover:text-[var(--text-primary)] truncate';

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
      } else if (e.key === 'Escape' && Object.keys(selectedPackages).length > 0) {
        e.preventDefault();
        clearSelection();
      }
    },
    [rows, focusedPackage, setFocusedPackage, virtualizer, toggleSelectPackage, selectedPackages, clearSelection],
  );

  // Resolve active context menu target against live rows + activeViewGen (never act on stale package!)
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

    if (ctxRow.origin === 'updatedSystem' && ctxRow.state !== 'uninstalledForUser') {
      list.push({
        id: 'reset-updates',
        label: t(lang, 'Reset Updates...', 'Gỡ bản cập nhật...'),
        icon: <RotateCcw size={14} className="text-[var(--text-muted)]" />,
        disabled: lockedOrBusy,
        title: lockTitle,
        onSelect: () => onRequestDryRun([{ packageId: ctxRow.packageId, action: 'resetUpdates' }]),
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

  const renderOptionalHeader = (col: OptionalColumnId) => {
    const meta: Record<
      OptionalColumnId,
      { en: string; vi: string; align: 'left' | 'right'; sort?: SortColumn; tipEn?: string; tipVi?: string }
    > = {
      apkSize: {
        en: 'APK Size',
        vi: 'Tệp APK',
        align: 'right',
        sort: 'apkSize',
        tipEn: 'Install APK file size (distinct from total app + user data storage)',
        tipVi: 'Dung lượng tệp cài đặt APK (khác với tổng dữ liệu ứng dụng)',
      },
      type: { en: 'Type', vi: 'Loại', align: 'left', sort: 'type' },
      version: { en: 'Version', vi: 'Phiên bản', align: 'left', sort: 'version' },
      installer: { en: 'Source', vi: 'Nguồn cài', align: 'left' },
      firstInstall: { en: 'Installed', vi: 'Cài đặt', align: 'right' },
      lastUpdate: { en: 'Updated', vi: 'Cập nhật', align: 'right', sort: 'lastUpdate' },
      storage: {
        en: 'Storage',
        vi: 'Dung lượng',
        align: 'right',
        sort: 'storage',
        tipEn: 'Total app + user data + cache from device diskstats',
        tipVi: 'Tổng dung lượng app + dữ liệu + bộ nhớ tạm',
      },
      userData: { en: 'Data', vi: 'Dữ liệu', align: 'right', sort: 'userData' },
      cache: { en: 'Cache', vi: 'Bộ nhớ tạm', align: 'right', sort: 'cache' },
    };
    const cfg = meta[col];
    const label = lang === 'vi' ? cfg.vi : cfg.en;
    const tip = cfg.tipEn ? (lang === 'vi' ? cfg.tipVi : cfg.tipEn) : undefined;
    const alignCls = cfg.align === 'right' ? 'justify-end text-right' : 'justify-start text-left';

    return (
      <div
        key={col}
        className={`relative h-full px-2 flex items-center ${alignCls} min-w-0`}
        title={tip}
      >
        {cfg.sort ? (
          <button
            type="button"
            onClick={() => toggleSort(cfg.sort!)}
            className={`${headerBtn} ${
              sortCol === cfg.sort ? 'text-[var(--text-primary)]' : 'text-[var(--text-muted)]'
            }`}
          >
            {sortIcon(cfg.sort)}
            <span>{label}</span>
          </button>
        ) : (
          <span className="type-footnote font-semibold text-[var(--text-muted)] truncate">
            {label}
          </span>
        )}
        <div
          role="separator"
          aria-orientation="vertical"
          data-dragging={draggingCol === col ? 'true' : undefined}
          title={t(lang, 'Drag to resize column · Double-click to reset', 'Kéo để đổi rộng cột · Nhấp đúp để đặt lại')}
          onMouseDown={(e) => startColResize(col, e)}
          onDoubleClick={() => setColumnWidth(col, DEFAULT_COLUMN_WIDTHS[col])}
          className="col-resize-handle"
        />
      </div>
    );
  };

  const renderOptionalCell = (col: OptionalColumnId, row: PackageRowDto) => {
    const det = detailsCache[row.packageId];
    const iconInfo = iconStates[row.packageId];
    const st = det?.storageBytes ?? storageOverview?.packages[row.packageId];
    const storageUnsupported = storageOverview?.supported === false;

    switch (col) {
      case 'apkSize': {
        const bytes = det?.totalApkSizeBytes ?? iconInfo?.sizeBytes ?? null;
        return (
          <div
            key={col}
            className="px-2 text-right text-[12px] text-[var(--text-muted)] tabular-nums truncate"
            title={
              det?.totalApkSizeBytes != null
                ? `${t(lang, 'Total APK files', 'Tổng tệp APK')}: ${formatBytes(det.totalApkSizeBytes)}`
                : iconInfo?.sizeBytes != null
                  ? `${t(lang, 'Base APK file', 'Tệp APK gốc')}: ${formatBytes(iconInfo.sizeBytes)}`
                  : t(lang, 'APK size not measured yet', 'Chưa đo tệp APK')
            }
          >
            {bytes != null && bytes > 0 ? formatBytes(bytes) : '—'}
          </div>
        );
      }
      case 'type':
        return (
          <div
            key={col}
            className="px-2 text-[12px] text-[var(--text-muted)] truncate"
          >
            {shortOriginLabel(row.origin, lang)}
          </div>
        );
      case 'version':
        return (
          <div
            key={col}
            className="px-2 text-[12px] text-[var(--text-muted)] tabular-nums truncate"
            title={det?.versionName ?? t(lang, 'Select app to load version', 'Chọn ứng dụng để tải phiên bản')}
          >
            {det?.versionName ?? '—'}
          </div>
        );
      case 'installer': {
        const inst = formatInstallerName(det?.installerPackage, lang);
        return (
          <div
            key={col}
            className="px-2 text-[12px] text-[var(--text-muted)] truncate"
            title={inst ? `${inst.name} (${inst.raw})` : undefined}
          >
            {inst ? inst.name : '—'}
          </div>
        );
      }
      case 'firstInstall':
        return (
          <div
            key={col}
            className="px-2 text-right text-[11.5px] text-[var(--text-muted)] tabular-nums truncate"
            title={det?.firstInstallTime ?? undefined}
          >
            {formatShortTimestamp(det?.firstInstallTime, lang)}
          </div>
        );
      case 'lastUpdate':
        return (
          <div
            key={col}
            className="px-2 text-right text-[11.5px] text-[var(--text-muted)] tabular-nums truncate"
            title={det?.lastUpdateTime ?? undefined}
          >
            {formatShortTimestamp(det?.lastUpdateTime, lang)}
          </div>
        );
      case 'storage': {
        if (storageUnsupported && !st) {
          return (
            <div key={col} className="px-2 text-right text-[11.5px] text-[var(--text-muted)]/70 truncate">
              {t(lang, 'N/A', 'Không hỗ trợ')}
            </div>
          );
        }
        const total = st
          ? (st.appBytes ?? 0) + (st.dataBytes ?? 0) + (st.cacheBytes ?? 0)
          : 0;
        return (
          <div
            key={col}
            className="px-2 text-right text-[12px] text-[var(--text-muted)] tabular-nums truncate"
          >
            {total > 0 ? formatBytes(total) : '—'}
          </div>
        );
      }
      case 'userData': {
        if (storageUnsupported && !st) {
          return (
            <div key={col} className="px-2 text-right text-[11.5px] text-[var(--text-muted)]/70 truncate">
              {t(lang, 'N/A', 'Không hỗ trợ')}
            </div>
          );
        }
        const d = st?.dataBytes;
        return (
          <div
            key={col}
            className="px-2 text-right text-[12px] text-[var(--text-muted)] tabular-nums truncate"
          >
            {d != null && d > 0 ? formatBytes(d) : '—'}
          </div>
        );
      }
      case 'cache': {
        if (storageUnsupported && !st) {
          return (
            <div key={col} className="px-2 text-right text-[11.5px] text-[var(--text-muted)]/70 truncate">
              {t(lang, 'N/A', 'Không hỗ trợ')}
            </div>
          );
        }
        const c = st?.cacheBytes;
        return (
          <div
            key={col}
            className="px-2 text-right text-[12px] text-[var(--text-muted)] tabular-nums truncate"
          >
            {c != null && c > 0 ? formatBytes(c) : '—'}
          </div>
        );
      }
    }
  };

  return (
    <div
      ref={tableRootRef}
      style={colCssVars}
      onKeyDown={handleTableKeyDown}
      className="apple-card-specular flex-1 min-h-0 flex flex-col rounded-[var(--radius-card)] border overflow-hidden"
    >
      {/* Sticky Column Header */}
      <div
        style={{ gridTemplateColumns: gridTemplate }}
        className="h-[34px] shrink-0 grid items-center px-1 border-b border-[var(--border)] bg-[var(--bg-card)] select-none"
      >
        <div />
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

        {activeOptionalCols.map((col) => renderOptionalHeader(col))}

        <div className="relative h-full px-2 flex items-center min-w-0">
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
          <div
            role="separator"
            aria-orientation="vertical"
            data-dragging={draggingCol === 'status' ? 'true' : undefined}
            onMouseDown={(e) => startColResize('status', e)}
            onDoubleClick={() => setColumnWidth('status', DEFAULT_COLUMN_WIDTHS.status)}
            className="col-resize-handle"
          />
        </div>

        <div className="relative h-full px-2 flex items-center min-w-0">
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

      {/* Virtualized Scroll Body — zero row animations, zero row blur */}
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
              const striped = vRow.index % 2 === 1;
              const stateTone =
                row.state === 'enabled'
                  ? 'success'
                  : row.state === 'disabled'
                    ? 'neutral'
                    : 'danger';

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
                  className={`grid items-center px-1 cursor-pointer transition-colors duration-100 ${
                    isFocused
                      ? 'bg-[var(--accent-soft)]'
                      : striped
                        ? 'bg-[var(--bg-row-alt)] hover:bg-[var(--bg-row-hover)]'
                        : 'bg-[var(--bg-card)] hover:bg-[var(--bg-row-hover)]'
                  }`}
                >
                  {/* Selection Checkbox or Red Safety Lock */}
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
                        className="w-6 h-6 rounded-[var(--radius-badge)] bg-[var(--danger-soft)] text-[var(--danger)] inline-flex items-center justify-center"
                      >
                        <Lock size={12.5} strokeWidth={2} />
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
                      size={iconDim}
                    />
                    <div className="min-w-0 flex flex-col justify-center">
                      <span
                        title={row.friendlyName}
                        className={`${
                          tableDensity === 'compact' ? 'text-[13px]' : 'text-[13.5px]'
                        } font-semibold leading-tight truncate ${
                          isFocused ? 'text-[var(--accent)]' : 'text-[var(--text-primary)]'
                        }`}
                      >
                        {row.friendlyName}
                      </span>
                      <span
                        title={row.packageId}
                        className="text-[11px] text-[var(--text-muted)] leading-tight truncate mt-0.5"
                      >
                        <span className="font-mono-code text-[11px]">{row.packageId}</span>
                        {!activeOptionalCols.includes('type') && (
                          <> · {shortOriginLabel(row.origin, lang)}</>
                        )}
                      </span>
                    </div>
                  </div>

                  {activeOptionalCols.map((col) => renderOptionalCell(col, row))}

                  {/* Status Badge */}
                  <div className="px-2 flex items-center min-w-0">
                    <PillBadge label={stateLabel(row.state, lang)} tone={stateTone} />
                  </div>

                  {/* Safety Tier Badge (icon + color + text — never color-only!) */}
                  <div className="px-2 flex items-center min-w-0">
                    <PillBadge
                      label={tierLabel(row.tier, lang)}
                      tone={row.safetyLocked ? 'danger' : tierTone(row.tier)}
                      icon={<TierGlyph tier={row.tier} locked={row.safetyLocked} />}
                    />
                  </div>
                </div>
              );
            })}
          </div>
        )}
      </div>

      {/* Liquid Glass Right-Click Context Menu */}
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
