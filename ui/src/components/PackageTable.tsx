import { useEffect, useMemo, useRef } from 'react';
import { useVirtualizer } from '@tanstack/react-virtual';
import { ArrowDown, ArrowUp, Lock } from 'lucide-react';
import { desktopApi } from '../api/tauri';
import { shortOriginLabel, stateLabel, t, tierLabel } from '../lib/i18n';
import { useAppStore } from '../store/useAppStore';
import type { ClassificationTier, PackageRowDto, SortColumn } from '../types/ipc';
import { AppIcon } from './AppIcon';
import { PillBadge } from './AppleControls';

function tierTone(tier: ClassificationTier) {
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

export function PackageTable({ rows }: { rows: PackageRowDto[] }) {
  const lang = useAppStore((s) => s.lang);
  const sortCol = useAppStore((s) => s.sortCol);
  const sortAsc = useAppStore((s) => s.sortAsc);
  const toggleSort = useAppStore((s) => s.toggleSort);
  const selectedPackages = useAppStore((s) => s.selectedPackages);
  const toggleSelectPackage = useAppStore((s) => s.toggleSelectPackage);
  const focusedPackage = useAppStore((s) => s.focusedPackage);
  const setFocusedPackage = useAppStore((s) => s.setFocusedPackage);
  const iconStates = useAppStore((s) => s.iconStates);
  const activeViewGen = useAppStore((s) => s.activeViewGen);

  const parentRef = useRef<HTMLDivElement>(null);
  const requestedSetRef = useRef<Set<string>>(new Set());

  // Reset requested icon set whenever device/user view generation changes
  useEffect(() => {
    requestedSetRef.current.clear();
  }, [activeViewGen]);

  const virtualizer = useVirtualizer({
    count: rows.length,
    getScrollElement: () => parentRef.current,
    estimateSize: () => 54,
    overscan: 8,
  });

  const virtualItems = virtualizer.getVirtualItems();

  // Lazily queue real APK icon extraction ONLY for currently visible rows (bounded <= 6 per pass)
  useEffect(() => {
    let queued = 0;
    for (const v of virtualItems) {
      if (queued >= 6) break;
      const row = rows[v.index];
      if (!row || !row.baseApkPath) continue;
      if (iconStates[row.packageId] || requestedSetRef.current.has(row.packageId)) continue;
      requestedSetRef.current.add(row.packageId);
      queued += 1;
      void desktopApi.requestPackageIcon(row.packageId, row.baseApkPath, false);
    }
  }, [virtualItems, rows, iconStates]);

  const sortIcon = (col: SortColumn) => {
    if (sortCol !== col) return null;
    return sortAsc ? <ArrowUp size={13} strokeWidth={2} /> : <ArrowDown size={13} strokeWidth={2} />;
  };

  const totalHeight = virtualizer.getTotalSize();

  const headerBtn = useMemo(
    () =>
      'inline-flex items-center gap-1 text-[12.5px] font-semibold leading-none cursor-pointer transition-colors hover:text-[var(--text-primary)]',
    [],
  );

  return (
    <div className="flex-1 min-h-0 flex flex-col rounded-[12px] bg-[var(--bg-card)] border border-[var(--border)] shadow-[var(--shadow-card)] overflow-hidden">
      {/* Sticky Header */}
      <div className="h-[36px] shrink-0 grid grid-cols-[40px_minmax(140px,1fr)_82px_108px] items-center px-1 border-b border-[var(--border)] bg-[var(--bg-card)]">
        <div />
        <div className="px-2">
          <button
            type="button"
            onClick={() => toggleSort('packageId')}
            className={`${headerBtn} ${sortCol === 'packageId' ? 'text-[var(--text-primary)]' : 'text-[var(--text-muted)]'}`}
          >
            {sortIcon('packageId')}
            <span>{t(lang, 'App', 'Ứng dụng')}</span>
          </button>
        </div>
        <div className="px-2">
          <button
            type="button"
            onClick={() => toggleSort('state')}
            className={`${headerBtn} ${sortCol === 'state' ? 'text-[var(--text-primary)]' : 'text-[var(--text-muted)]'}`}
          >
            {sortIcon('state')}
            <span>{t(lang, 'Status', 'Trạng thái')}</span>
          </button>
        </div>
        <div className="px-2">
          <button
            type="button"
            onClick={() => toggleSort('tier')}
            className={`${headerBtn} ${sortCol === 'tier' ? 'text-[var(--text-primary)]' : 'text-[var(--text-muted)]'}`}
          >
            {sortIcon('tier')}
            <span>{t(lang, 'Safety', 'Đánh giá')}</span>
          </button>
        </div>
      </div>

      {/* Virtualized Rows (Zero animation on rows for maximum 60/120fps scroll performance) */}
      <div ref={parentRef} className="flex-1 min-h-0 overflow-y-auto contain-strict">
        {rows.length === 0 ? (
          <div className="h-full flex items-center justify-center text-[13.5px] text-[var(--text-muted)] p-6">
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
                  tabIndex={0}
                  onClick={() => setFocusedPackage(row.packageId, true)}
                  onKeyDown={(e) => {
                    if (e.key === 'Enter' || e.key === ' ') {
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
                  }}
                  className={`grid grid-cols-[40px_minmax(140px,1fr)_82px_108px] items-center px-1 cursor-pointer transition-colors ${
                    isFocused
                      ? 'bg-[var(--accent-soft)]'
                      : striped
                        ? 'bg-[var(--bg-row-alt)] hover:bg-[var(--bg-control)]/55'
                        : 'bg-[var(--bg-card)] hover:bg-[var(--bg-control)]/55'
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
                          t(lang, 'Protected system component', 'Thành phần hệ thống được bảo vệ')
                        }
                        className="w-6 h-6 rounded-[6px] bg-[var(--danger-soft)] text-[var(--danger)] inline-flex items-center justify-center"
                      >
                        <Lock size={13} strokeWidth={2} />
                      </span>
                    ) : (
                      <input
                        type="checkbox"
                        aria-label={`Select ${row.friendlyName}`}
                        checked={isSelected}
                        onChange={() => toggleSelectPackage(row.packageId)}
                        className="w-4 h-4 rounded accent-[var(--accent)] cursor-pointer"
                      />
                    )}
                  </div>

                  {/* App Icon + Friendly Name + Package ID */}
                  <div className="flex items-center gap-2.5 px-2 min-w-0">
                    <AppIcon
                      packageId={row.packageId}
                      friendlyName={row.friendlyName}
                      origin={row.origin}
                      cacheKey={iconInfo?.status === 'ready' ? iconInfo.cacheKey : undefined}
                      size={30}
                    />
                    <div className="min-w-0 flex-1">
                      <div
                        className={`text-[13.5px] font-semibold truncate leading-tight ${
                          isFocused ? 'text-[var(--accent)]' : 'text-[var(--text-primary)]'
                        }`}
                      >
                        {row.friendlyName}
                      </div>
                      <div className="text-[11.5px] text-[var(--text-muted)] truncate leading-tight mt-0.5">
                        {row.packageId} · {shortOriginLabel(row.origin, lang)}
                      </div>
                    </div>
                  </div>

                  {/* State Badge */}
                  <div className="px-2">
                    <PillBadge label={stateLabel(row.state, lang)} tone={stateTone} />
                  </div>

                  {/* Safety Tier Badge */}
                  <div className="px-2">
                    <PillBadge label={tierLabel(row.tier, lang)} tone={tierTone(row.tier)} />
                  </div>
                </div>
              );
            })}
          </div>
        )}
      </div>
    </div>
  );
}
