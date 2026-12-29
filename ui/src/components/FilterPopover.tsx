import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import { createPortal } from 'react-dom';
import { RotateCcw, ShieldAlert, SlidersHorizontal } from 'lucide-react';
import { AnimatePresence, motion } from 'motion/react';
import { t, tierLabel } from '../lib/i18n';
import { INSTANT_TRANSITION, SPRING_SNAPPY } from '../lib/motion';
import { useAppStore } from '../store/useAppStore';
import type { ClassificationTier, OriginFilter, StatusFilter } from '../types/ipc';
import { AppleButton, AppleCheckbox, SegmentedControl } from './AppleControls';

const TIERS: ClassificationTier[] = [
  'recommended',
  'optional',
  'advanced',
  'expert',
  'unsafe',
  'unknown',
];

export function countActiveFilters(state: {
  originFilter: OriginFilter;
  statusFilter: StatusFilter;
  tierFilters: Record<ClassificationTier, boolean>;
  riskOnly: boolean;
}): number {
  let count = 0;
  if (state.originFilter !== 'all') count += 1;
  if (state.statusFilter !== 'all') count += 1;
  if (TIERS.some((tier) => !state.tierFilters[tier])) count += 1;
  if (state.riskOnly) count += 1;
  return count;
}

export function FilterPopover({
  riskCount,
  disabledCount,
  removedCount,
}: {
  riskCount: number;
  disabledCount: number;
  removedCount: number;
}) {
  const lang = useAppStore((s) => s.lang);
  const originFilter = useAppStore((s) => s.originFilter);
  const setOriginFilter = useAppStore((s) => s.setOriginFilter);
  const statusFilter = useAppStore((s) => s.statusFilter);
  const setStatusFilter = useAppStore((s) => s.setStatusFilter);
  const tierFilters = useAppStore((s) => s.tierFilters);
  const toggleTierFilter = useAppStore((s) => s.toggleTierFilter);
  const riskOnly = useAppStore((s) => s.riskOnly);
  const setRiskOnly = useAppStore((s) => s.setRiskOnly);
  const resetFilters = useAppStore((s) => s.resetFilters);
  const reduced = useAppStore((s) => s.reducedEffects);

  const [open, setOpen] = useState(false);
  const [pos, setPos] = useState({ left: 16, top: 100 });
  const btnRef = useRef<HTMLButtonElement>(null);
  const popRef = useRef<HTMLDivElement>(null);

  const activeCount = countActiveFilters({
    originFilter,
    statusFilter,
    tierFilters,
    riskOnly,
  });

  useLayoutEffect(() => {
    if (!open || !btnRef.current) return;
    const r = btnRef.current.getBoundingClientRect();
    const pw = 312;
    const ph = 420;
    setPos({
      left: Math.max(8, Math.min(r.right - pw, window.innerWidth - pw - 8)),
      top: Math.max(8, Math.min(r.bottom + 6, window.innerHeight - ph - 8)),
    });
  }, [open]);

  useEffect(() => {
    if (!open) return;
    const onDown = (e: MouseEvent) => {
      const target = e.target as Node;
      if (
        btnRef.current &&
        !btnRef.current.contains(target) &&
        (!popRef.current || !popRef.current.contains(target))
      ) {
        setOpen(false);
      }
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.preventDefault();
        setOpen(false);
        btnRef.current?.focus();
      }
    };
    const onResize = () => setOpen(false);
    window.addEventListener('mousedown', onDown);
    window.addEventListener('keydown', onKey);
    window.addEventListener('resize', onResize);
    return () => {
      window.removeEventListener('mousedown', onDown);
      window.removeEventListener('keydown', onKey);
      window.removeEventListener('resize', onResize);
    };
  }, [open]);

  return (
    <div className="relative shrink-0">
      <AppleButton
        ref={btnRef}
        variant="toggle"
        active={open || activeCount > 0}
        aria-haspopup="dialog"
        aria-expanded={open}
        icon={<SlidersHorizontal size={14} />}
        title={t(
          lang,
          'Filter by app type, status, safety level, or risk signals',
          'Lọc theo loại ứng dụng, trạng thái, mức an toàn hoặc rủi ro',
        )}
        onClick={() => setOpen((v) => !v)}
      >
        <span>{t(lang, 'Filters', 'Bộ lọc')}</span>
        {activeCount > 0 && (
          <span
            aria-label={`${activeCount} ${t(lang, 'active filters', 'bộ lọc đang bật')}`}
            className="ml-0.5 min-w-[18px] h-[18px] px-1 rounded-full bg-[var(--accent)] text-white text-[11px] font-semibold inline-flex items-center justify-center tabular-nums"
          >
            {activeCount}
          </span>
        )}
      </AppleButton>

      {createPortal(
        <AnimatePresence>
          {open && (
            <motion.div
              key="apps-filter-popover"
              ref={popRef}
              role="dialog"
              aria-label={t(lang, 'Application Filters', 'Bộ lọc ứng dụng')}
              style={{ left: pos.left, top: pos.top }}
              initial={reduced ? false : { opacity: 0, y: -4, scale: 0.98 }}
              animate={{ opacity: 1, y: 0, scale: 1 }}
              exit={reduced ? undefined : { opacity: 0, y: -4, scale: 0.98 }}
              transition={reduced ? INSTANT_TRANSITION : SPRING_SNAPPY}
              className="apple-glass-popover fixed z-50 w-[312px] max-w-[calc(100vw-16px)] rounded-[var(--radius-menu)] border p-3.5 select-none flex flex-col gap-3"
            >
              {/* Header */}
              <div className="flex items-center justify-between gap-2">
                <span className="text-[13px] font-semibold text-[var(--text-primary)]">
                  {t(lang, 'Filters', 'Bộ lọc')}
                  {activeCount > 0 && (
                    <span className="ml-1.5 text-[12px] font-normal text-[var(--accent)] tabular-nums">
                      ({activeCount})
                    </span>
                  )}
                </span>
                <AppleButton
                  variant="link"
                  disabled={activeCount === 0}
                  icon={<RotateCcw size={12} />}
                  onClick={resetFilters}
                  className="px-1 text-[12px]"
                >
                  {t(lang, 'Reset Filters', 'Đặt lại bộ lọc')}
                </AppleButton>
              </div>

              {/* Group 1: Application Type */}
              <div className="flex flex-col gap-1.5">
                <div className="type-caption text-[var(--text-muted)] uppercase tracking-wide">
                  {t(lang, 'Application Type', 'Loại ứng dụng')}
                </div>
                <SegmentedControl
                  layoutId="filter-origin-pill"
                  ariaLabel={t(lang, 'Application Type', 'Loại ứng dụng')}
                  fullWidth
                  value={originFilter}
                  onChange={setOriginFilter}
                  options={[
                    { value: 'all', label: t(lang, 'All', 'Tất cả') },
                    { value: 'user', label: t(lang, 'User', 'Người dùng') },
                    { value: 'system', label: t(lang, 'System', 'Hệ thống') },
                  ]}
                />
              </div>

              <div className="border-t border-[var(--border)]" />

              {/* Group 2: Status */}
              <div className="flex flex-col gap-1.5">
                <div className="type-caption text-[var(--text-muted)] uppercase tracking-wide">
                  {t(lang, 'Status', 'Trạng thái')}
                </div>
                <div className="grid grid-cols-2 gap-1.5">
                  {(
                    [
                      ['all', t(lang, 'All', 'Tất cả')],
                      ['enabled', t(lang, 'Active', 'Đang bật')],
                      [
                        'disabled',
                        disabledCount > 0
                          ? `${t(lang, 'Disabled', 'Đã tắt')} (${disabledCount})`
                          : t(lang, 'Disabled', 'Đã tắt'),
                      ],
                      [
                        'uninstalledForUser',
                        removedCount > 0
                          ? `${t(lang, 'Removed', 'Đã gỡ')} (${removedCount})`
                          : t(lang, 'Removed', 'Đã gỡ'),
                      ],
                    ] as Array<[StatusFilter, string]>
                  ).map(([val, lbl]) => (
                    <AppleButton
                      key={val}
                      variant="toggle"
                      size="compact"
                      active={statusFilter === val}
                      onClick={() => setStatusFilter(val)}
                      className="w-full justify-center"
                    >
                      {lbl}
                    </AppleButton>
                  ))}
                </div>
              </div>

              <div className="border-t border-[var(--border)]" />

              {/* Group 3: Safety Classification */}
              <div className="flex flex-col gap-1.5">
                <div className="type-caption text-[var(--text-muted)] uppercase tracking-wide">
                  {t(lang, 'Safety Classification', 'Phân loại an toàn')}
                </div>
                <div className="grid grid-cols-2 gap-x-3 gap-y-1.5">
                  {TIERS.map((tier) => (
                    <AppleCheckbox
                      key={tier}
                      size="sm"
                      checked={tierFilters[tier]}
                      onChange={() => toggleTierFilter(tier)}
                      label={
                        <span className="text-[12.5px] text-[var(--text-primary)]">
                          {tierLabel(tier, lang)}
                        </span>
                      }
                    />
                  ))}
                </div>
              </div>

              <div className="border-t border-[var(--border)]" />

              {/* Group 4: Risk Indicators */}
              <div className="flex flex-col gap-1.5">
                <div className="type-caption text-[var(--text-muted)] uppercase tracking-wide">
                  {t(lang, 'Risk Indicators', 'Tín hiệu rủi ro')}
                </div>
                <AppleCheckbox
                  size="sm"
                  tone="warning"
                  checked={riskOnly}
                  onChange={setRiskOnly}
                  label={
                    <span className="inline-flex items-center gap-1.5 text-[12.5px] text-[var(--text-primary)]">
                      <ShieldAlert size={13} className="text-[var(--warning)] shrink-0" />
                      <span>
                        {t(lang, 'Ad / Risk signals only', 'Nghi quảng cáo / rủi ro')}
                        {riskCount > 0 ? ` (${riskCount})` : ''}
                      </span>
                    </span>
                  }
                />
              </div>
            </motion.div>
          )}
        </AnimatePresence>,
        document.body,
      )}
    </div>
  );
}
