import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from 'react';
import { createPortal } from 'react-dom';
import { AnimatePresence, motion } from 'motion/react';
import { INSTANT_TRANSITION, SPRING_SNAPPY } from '../lib/motion';
import { useAppStore } from '../store/useAppStore';

export interface ContextMenuItem {
  id: string;
  label: string;
  icon?: ReactNode;
  danger?: boolean;
  disabled?: boolean;
  title?: string;
  dividerBefore?: boolean;
  onSelect: () => void;
}

export function ContextMenu({
  open,
  x,
  y,
  ariaLabel,
  items,
  onClose,
}: {
  open: boolean;
  x: number;
  y: number;
  ariaLabel: string;
  items: ContextMenuItem[];
  onClose: () => void;
}) {
  const reduced = useAppStore((s) => s.reducedEffects);
  const menuRef = useRef<HTMLDivElement>(null);
  const [pos, setPos] = useState({ left: x, top: y });
  const [activeIndex, setActiveIndex] = useState<number>(-1);

  // Clamp coordinates cleanly inside viewport
  useLayoutEffect(() => {
    if (!open) return;
    const vw = window.innerWidth;
    const vh = window.innerHeight;
    const mw = menuRef.current?.offsetWidth ?? 220;
    const mh = menuRef.current?.offsetHeight ?? items.length * 34 + 16;
    setPos({
      left: Math.max(8, Math.min(x, vw - mw - 8)),
      top: Math.max(8, Math.min(y, vh - mh - 8)),
    });
    setActiveIndex(-1);
  }, [open, x, y, items.length]);

  useEffect(() => {
    if (!open) return;

    const enabledIndices = items
      .map((item, i) => (item.disabled ? -1 : i))
      .filter((i) => i >= 0);

    const onMouseDown = (e: MouseEvent) => {
      if (menuRef.current && !menuRef.current.contains(e.target as Node)) {
        onClose();
      }
    };
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.preventDefault();
        e.stopPropagation();
        onClose();
      } else if (e.key === 'ArrowDown' && enabledIndices.length > 0) {
        e.preventDefault();
        setActiveIndex((cur) => {
          const posIdx = enabledIndices.indexOf(cur);
          return enabledIndices[(posIdx + 1) % enabledIndices.length];
        });
      } else if (e.key === 'ArrowUp' && enabledIndices.length > 0) {
        e.preventDefault();
        setActiveIndex((cur) => {
          const posIdx = enabledIndices.indexOf(cur);
          return enabledIndices[(posIdx - 1 + enabledIndices.length) % enabledIndices.length];
        });
      } else if (e.key === 'Enter' && activeIndex >= 0) {
        const target = items[activeIndex];
        if (target && !target.disabled) {
          e.preventDefault();
          onClose();
          target.onSelect();
        }
      }
    };
    const onScrollOrResize = () => onClose();

    window.addEventListener('mousedown', onMouseDown);
    window.addEventListener('keydown', onKeyDown, true);
    window.addEventListener('resize', onScrollOrResize);
    window.addEventListener('blur', onScrollOrResize);
    return () => {
      window.removeEventListener('mousedown', onMouseDown);
      window.removeEventListener('keydown', onKeyDown, true);
      window.removeEventListener('resize', onScrollOrResize);
      window.removeEventListener('blur', onScrollOrResize);
    };
  }, [open, items, activeIndex, onClose]);

  return createPortal(
    <AnimatePresence>
      {open && (
        <motion.div
          key="apple-context-menu"
          ref={menuRef}
          role="menu"
          aria-label={ariaLabel}
          style={{ left: pos.left, top: pos.top }}
          initial={reduced ? false : { opacity: 0, scale: 0.96, y: -4 }}
          animate={{ opacity: 1, scale: 1, y: 0 }}
          exit={reduced ? undefined : { opacity: 0, scale: 0.96, y: -4 }}
          transition={reduced ? INSTANT_TRANSITION : SPRING_SNAPPY}
          className="apple-glass-popover fixed z-50 min-w-[238px] rounded-[var(--radius-menu)] border p-1.5 select-none"
        >
          {items.map((item, idx) => {
            const focused = idx === activeIndex;
            return (
              <div key={item.id}>
                {item.dividerBefore && <div className="my-1 border-t border-[var(--border)]" />}
                <button
                  type="button"
                  role="menuitem"
                  disabled={item.disabled}
                  title={item.title}
                  onMouseEnter={() => !item.disabled && setActiveIndex(idx)}
                  onClick={() => {
                    if (item.disabled) return;
                    onClose();
                    item.onSelect();
                  }}
                  className={`w-full flex items-center gap-2.5 h-[var(--control-h-md)] px-3 rounded-[var(--radius-control)] border text-left text-[14.5px] font-medium transition-colors cursor-pointer disabled:opacity-45 disabled:cursor-not-allowed ${
                    item.danger
                      ? focused
                        ? 'bg-[var(--danger-soft)] border-[color-mix(in_srgb,var(--danger)_30%,transparent)] text-[var(--danger)]'
                        : 'border-transparent text-[var(--danger)] hover:bg-[var(--danger-soft)]'
                      : focused
                        ? 'bg-[var(--accent-soft)] border-[var(--accent-border)] text-[var(--accent)]'
                        : 'border-transparent text-[var(--text-primary)] hover:bg-[var(--bg-control)]'
                  }`}
                >
                  {item.icon && (
                    <span className="inline-flex items-center justify-center shrink-0">
                      {item.icon}
                    </span>
                  )}
                  <span className="truncate leading-[1.35]">{item.label}</span>
                </button>
              </div>
            );
          })}
        </motion.div>
      )}
    </AnimatePresence>,
    document.body,
  );
}
