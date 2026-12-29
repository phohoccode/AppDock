import { useEffect, useLayoutEffect, useRef, useState, type RefObject } from 'react';
import { createPortal } from 'react-dom';
import { Columns3, Database, RotateCcw } from 'lucide-react';
import { AnimatePresence, motion } from 'motion/react';
import { t } from '../lib/i18n';
import { INSTANT_TRANSITION, SPRING_SNAPPY } from '../lib/motion';
import { useAppStore } from '../store/useAppStore';
import type { OptionalColumnId } from '../types/ipc';
import { AppleButton, AppleCheckbox, SegmentedControl } from './AppleControls';

const COLUMN_OPTIONS: Array<{
  id: OptionalColumnId;
  en: string;
  vi: string;
  group: 'core' | 'metadata' | 'storage';
}> = [
  { id: 'apkSize', en: 'APK Size', vi: 'Tệp APK', group: 'core' },
  { id: 'type', en: 'App Type', vi: 'Loại ứng dụng', group: 'core' },
  { id: 'version', en: 'Version', vi: 'Phiên bản', group: 'metadata' },
  { id: 'installer', en: 'Install Source', vi: 'Nguồn cài đặt', group: 'metadata' },
  { id: 'firstInstall', en: 'Installed Date', vi: 'Ngày cài đặt', group: 'metadata' },
  { id: 'lastUpdate', en: 'Updated Date', vi: 'Ngày cập nhật', group: 'metadata' },
  { id: 'storage', en: 'Total Storage', vi: 'Tổng dung lượng', group: 'storage' },
  { id: 'userData', en: 'User Data', vi: 'Dữ liệu người dùng', group: 'storage' },
  { id: 'cache', en: 'Cache', vi: 'Bộ nhớ tạm', group: 'storage' },
];

export function ColumnsPopover({
  onLoadStorage,
  open: controlledOpen,
  onOpenChange,
  anchorRef,
  hideTrigger = false,
}: {
  onLoadStorage: () => void;
  open?: boolean;
  onOpenChange?: (open: boolean) => void;
  anchorRef?: RefObject<HTMLElement | null>;
  hideTrigger?: boolean;
}) {
  const lang = useAppStore((s) => s.lang);
  const visibleColumns = useAppStore((s) => s.visibleColumns);
  const toggleTableColumn = useAppStore((s) => s.toggleTableColumn);
  const tableDensity = useAppStore((s) => s.tableDensity);
  const setTableDensity = useAppStore((s) => s.setTableDensity);
  const resetColumns = useAppStore((s) => s.resetColumns);
  const resetLayout = useAppStore((s) => s.resetLayout);
  const activeDevice = useAppStore((s) => s.activeDevice);
  const loadingStorage = useAppStore((s) => s.loadingStorage);
  const loadingPackages = useAppStore((s) => s.loadingPackages);
  const storageOverview = useAppStore((s) => s.storageOverview);
  const reduced = useAppStore((s) => s.reducedEffects);

  const [internalOpen, setInternalOpen] = useState(false);
  const open = controlledOpen !== undefined ? controlledOpen : internalOpen;
  const setOpen = (next: boolean | ((prev: boolean) => boolean)) => {
    const resolved = typeof next === 'function' ? next(open) : next;
    if (onOpenChange) onOpenChange(resolved);
    if (controlledOpen === undefined) setInternalOpen(resolved);
  };

  const [pos, setPos] = useState({ left: 16, top: 96 });
  const btnRef = useRef<HTMLButtonElement>(null);
  const popRef = useRef<HTMLDivElement>(null);

  useLayoutEffect(() => {
    const anchor = anchorRef?.current ?? btnRef.current;
    if (!open || !anchor) return;
    const r = anchor.getBoundingClientRect();
    const pw = 268;
    const ph = 420;
    setPos({
      left: Math.max(8, Math.min(r.right - pw, window.innerWidth - pw - 8)),
      top: Math.max(8, Math.min(r.bottom + 6, window.innerHeight - ph - 8)),
    });
  }, [open, anchorRef]);

  useEffect(() => {
    if (!open) return;
    const onDown = (e: MouseEvent) => {
      const target = e.target as Node;
      const anchor = anchorRef?.current ?? btnRef.current;
      if (
        (!anchor || !anchor.contains(target)) &&
        (!popRef.current || !popRef.current.contains(target))
      ) {
        setOpen(false);
      }
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.preventDefault();
        setOpen(false);
        (anchorRef?.current ?? btnRef.current)?.focus();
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
  }, [open, anchorRef]);

  const activeExtraCount = COLUMN_OPTIONS.filter((c) => visibleColumns[c.id]).length;

  return (
    <div className={hideTrigger ? 'contents' : 'relative'}>
      {!hideTrigger && (
        <AppleButton
          ref={btnRef}
          variant="toggle"
          active={open}
          aria-haspopup="dialog"
          aria-expanded={open}
          icon={<Columns3 size={14} />}
          title={t(lang, 'Customize table columns & density', 'Tùy chỉnh cột hiển thị & mật độ bảng')}
          onClick={() => setOpen((v) => !v)}
        >
          <span className="hidden sm:inline">{t(lang, 'Columns', 'Cột')}</span>
          {activeExtraCount > 1 && (
            <span className="tabular-nums text-[11px] opacity-80">({activeExtraCount})</span>
          )}
        </AppleButton>
      )}

      {createPortal(
        <AnimatePresence>
          {open && (
            <motion.div
              key="columns-popover"
              ref={popRef}
              role="dialog"
              aria-label={t(lang, 'Table Columns & Density', 'Cột & mật độ bảng')}
              style={{ left: pos.left, top: pos.top }}
              initial={reduced ? false : { opacity: 0, y: -4, scale: 0.98 }}
              animate={{ opacity: 1, y: 0, scale: 1 }}
              exit={reduced ? undefined : { opacity: 0, y: -4, scale: 0.98 }}
              transition={reduced ? INSTANT_TRANSITION : SPRING_SNAPPY}
              className="apple-glass-popover fixed z-50 w-[268px] rounded-[var(--radius-menu)] border p-3 select-none flex flex-col gap-3"
            >
              {/* Density */}
              <div className="flex flex-col gap-1.5">
                <div className="type-caption text-[var(--text-muted)] uppercase tracking-wide">
                  {t(lang, 'Row Density', 'Mật độ hàng')}
                </div>
                <SegmentedControl
                  layoutId="table-density-pill"
                  ariaLabel={t(lang, 'Row density', 'Mật độ hàng')}
                  fullWidth
                  value={tableDensity}
                  onChange={setTableDensity}
                  options={[
                    { value: 'comfortable', label: t(lang, 'Comfortable', 'Thoải mái') },
                    { value: 'compact', label: t(lang, 'Compact', 'Gọn') },
                  ]}
                />
              </div>

              <div className="border-t border-[var(--border)]" />

              {/* Visible Columns */}
              <div className="flex flex-col gap-1.5">
                <div className="type-caption text-[var(--text-muted)] uppercase tracking-wide">
                  {t(lang, 'Visible Columns', 'Cột hiển thị')}
                </div>
                <div className="flex flex-col gap-1.5">
                  {COLUMN_OPTIONS.map((col) => (
                    <AppleCheckbox
                      key={col.id}
                      size="sm"
                      checked={visibleColumns[col.id]}
                      onChange={() => toggleTableColumn(col.id)}
                      label={
                        <span className="text-[12.5px] text-[var(--text-primary)]">
                          {lang === 'vi' ? col.vi : col.en}
                        </span>
                      }
                    />
                  ))}
                </div>
              </div>

              {/* Storage measurement helper */}
              <div className="border-t border-[var(--border)] pt-2.5 flex flex-col gap-2">
                <AppleButton
                  variant="secondary"
                  size="compact"
                  disabled={!activeDevice || loadingStorage || loadingPackages}
                  icon={<Database size={13} className="text-[var(--text-muted)]" />}
                  onClick={() => {
                    onLoadStorage();
                    setOpen(false);
                  }}
                  className="w-full"
                >
                  {loadingStorage
                    ? t(lang, 'Measuring storage...', 'Đang đo dung lượng...')
                    : storageOverview
                      ? t(lang, 'Refresh Storage Stats', 'Đo lại dung lượng máy')
                      : t(lang, 'Measure Storage Stats', 'Đo dung lượng từng app')}
                </AppleButton>

                <div className="flex items-center justify-between gap-2">
                  <AppleButton
                    variant="link"
                    onClick={() => {
                      resetColumns();
                    }}
                    icon={<RotateCcw size={12} />}
                    className="px-1 text-[12px]"
                  >
                    {t(lang, 'Reset Columns', 'Đặt lại cột')}
                  </AppleButton>
                  <AppleButton
                    variant="link"
                    onClick={() => {
                      resetLayout();
                      setOpen(false);
                    }}
                    className="px-1 text-[12px]"
                  >
                    {t(lang, 'Reset Layout', 'Đặt lại bố cục')}
                  </AppleButton>
                </div>
              </div>
            </motion.div>
          )}
        </AnimatePresence>,
        document.body,
      )}
    </div>
  );
}
