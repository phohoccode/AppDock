import type { KeyboardEvent, ReactNode } from 'react';
import { ChevronRight } from 'lucide-react';
import { AnimatePresence, motion } from 'motion/react';
import { INSTANT_TRANSITION, SPRING_GENTLE, SPRING_SNAPPY } from '../lib/motion';
import { useAppStore } from '../store/useAppStore';

export const APPLE_SPRING = SPRING_SNAPPY;

interface ButtonProps extends React.ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: 'primary' | 'secondary' | 'danger' | 'ghost' | 'toggle';
  size?: 'default' | 'compact';
  active?: boolean;
  icon?: ReactNode;
  children?: ReactNode;
}

export function AppleButton({
  variant = 'secondary',
  size = 'default',
  active = false,
  icon,
  children,
  className = '',
  disabled,
  ...rest
}: ButtonProps) {
  const heightCls = size === 'compact' ? 'h-[30px] px-2.5 text-[12.5px]' : 'h-[34px] px-3 text-[13.5px]';
  const base = `inline-flex items-center justify-center gap-1.5 ${heightCls} rounded-[var(--radius-control)] font-semibold leading-none whitespace-nowrap transition-[background-color,border-color,color,transform,filter] duration-150 cursor-pointer disabled:opacity-45 disabled:cursor-not-allowed active:scale-[0.975]`;

  let style = '';
  if (variant === 'primary') {
    style =
      'bg-[var(--accent)] text-white hover:bg-[var(--accent-hover)] border border-transparent shadow-[0_1px_2px_rgba(0,0,0,0.12),inset_0_1px_0_rgba(255,255,255,0.22)]';
  } else if (variant === 'danger') {
    style =
      'bg-[var(--danger-soft)] text-[var(--danger)] border border-[color-mix(in_srgb,var(--danger)_34%,transparent)] hover:brightness-95 dark:hover:brightness-110';
  } else if (variant === 'toggle') {
    style = active
      ? 'bg-[var(--accent-soft)] text-[var(--accent)] border border-[color-mix(in_srgb,var(--accent)_42%,transparent)]'
      : 'bg-[var(--bg-card)] text-[var(--text-primary)] border border-[var(--border)] hover:bg-[var(--bg-control)] shadow-[var(--shadow-card)]';
  } else if (variant === 'ghost') {
    style =
      'bg-transparent text-[var(--text-muted)] hover:bg-[var(--bg-control)] hover:text-[var(--text-primary)]';
  } else {
    style =
      'bg-[var(--bg-card)] text-[var(--text-primary)] border border-[var(--border)] hover:bg-[var(--bg-control)] shadow-[var(--shadow-card)]';
  }

  return (
    <button type="button" disabled={disabled} className={`${base} ${style} ${className}`} {...rest}>
      {icon && <span className="inline-flex items-center justify-center shrink-0">{icon}</span>}
      {children && <span className="inline-flex items-center leading-none">{children}</span>}
    </button>
  );
}

interface SegmentedOption<T extends string> {
  value: T;
  label: string;
}

export function SegmentedControl<T extends string>({
  layoutId,
  value,
  options,
  onChange,
  ariaLabel,
}: {
  layoutId: string;
  value: T;
  options: SegmentedOption<T>[];
  onChange: (v: T) => void;
  ariaLabel?: string;
}) {
  const reduced = useAppStore((s) => s.reducedEffects);

  const handleKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    const idx = options.findIndex((o) => o.value === value);
    if (idx < 0) return;
    if (e.key === 'ArrowRight') {
      e.preventDefault();
      onChange(options[(idx + 1) % options.length].value);
    } else if (e.key === 'ArrowLeft') {
      e.preventDefault();
      onChange(options[(idx - 1 + options.length) % options.length].value);
    }
  };

  return (
    <div
      role="tablist"
      aria-label={ariaLabel}
      onKeyDown={handleKeyDown}
      className="inline-flex items-center h-[34px] p-[3px] rounded-[var(--radius-seg)] bg-[var(--bg-control)] gap-0.5 shrink-0"
    >
      {options.map((opt) => {
        const active = opt.value === value;
        return (
          <button
            key={opt.value}
            type="button"
            role="tab"
            aria-selected={active}
            tabIndex={active ? 0 : -1}
            onClick={() => !active && onChange(opt.value)}
            className={`relative h-[28px] px-2.5 rounded-[var(--radius-control)] text-[13px] font-semibold leading-none whitespace-nowrap cursor-pointer transition-colors ${
              active
                ? 'text-[var(--text-primary)]'
                : 'text-[var(--text-muted)] hover:text-[var(--text-primary)]'
            }`}
          >
            {active && (
              <motion.span
                layoutId={reduced ? undefined : layoutId}
                transition={reduced ? INSTANT_TRANSITION : SPRING_SNAPPY}
                className="absolute inset-0 rounded-[var(--radius-control)] bg-[var(--bg-card-elevated)] border border-[var(--border)] shadow-[var(--shadow-thumb)]"
              />
            )}
            <span className="relative z-10 inline-flex items-center tabular-nums">{opt.label}</span>
          </button>
        );
      })}
    </div>
  );
}

export function PillBadge({
  label,
  tone = 'neutral',
  className = '',
}: {
  label: string;
  tone?: 'neutral' | 'accent' | 'success' | 'warning' | 'danger' | 'expert';
  className?: string;
}) {
  const palette: Record<string, string> = {
    neutral: 'bg-[var(--bg-control)] text-[var(--text-muted)]',
    accent: 'bg-[var(--accent-soft)] text-[var(--accent)]',
    success: 'bg-[var(--success-soft)] text-[var(--success)]',
    warning: 'bg-[var(--warning-soft)] text-[var(--warning)]',
    danger: 'bg-[var(--danger-soft)] text-[var(--danger)]',
    expert: 'bg-[var(--warning-soft)] text-[var(--expert)]',
  };
  return (
    <span
      className={`inline-flex items-center justify-center h-[22px] px-2 rounded-[var(--radius-badge)] type-caption whitespace-nowrap shrink-0 ${palette[tone]} ${className}`}
    >
      {label}
    </span>
  );
}

export function AppleCard({
  children,
  className = '',
}: {
  children: ReactNode;
  className?: string;
}) {
  return (
    <section
      className={`apple-card-specular rounded-[var(--radius-card)] border p-4 ${className}`}
    >
      {children}
    </section>
  );
}

export function FormRow({
  label,
  labelWidth = 160,
  children,
}: {
  label: string;
  labelWidth?: number;
  children: ReactNode;
}) {
  return (
    <div className="flex flex-wrap items-center gap-3 min-h-[34px]">
      <div
        style={{ width: labelWidth }}
        className="type-subheadline font-semibold text-[var(--text-muted)] shrink-0"
      >
        {label}
      </div>
      <div className="flex items-center gap-2 flex-1 min-w-[200px]">{children}</div>
    </div>
  );
}

/**
 * GPU-composited Apple Disclosure panel (transform + opacity only, zero height layout thrashing).
 */
export function AppleDisclosure({
  title,
  open,
  onToggle,
  children,
  className = '',
}: {
  title: string;
  open: boolean;
  onToggle: () => void;
  children: ReactNode;
  className?: string;
}) {
  const reduced = useAppStore((s) => s.reducedEffects);
  return (
    <div className={className}>
      <button
        type="button"
        aria-expanded={open}
        onClick={onToggle}
        className="flex items-center gap-1.5 type-subheadline font-semibold text-[var(--text-muted)] hover:text-[var(--text-primary)] cursor-pointer transition-colors"
      >
        <motion.span
          animate={{ rotate: open ? 90 : 0 }}
          transition={reduced ? INSTANT_TRANSITION : SPRING_SNAPPY}
          className="inline-flex items-center justify-center shrink-0"
        >
          <ChevronRight size={14} />
        </motion.span>
        <span>{title}</span>
      </button>
      <AnimatePresence initial={false}>
        {open && (
          <motion.div
            key="disclosure-body"
            initial={reduced ? false : { opacity: 0, y: -4 }}
            animate={{ opacity: 1, y: 0 }}
            exit={reduced ? undefined : { opacity: 0, y: -4 }}
            transition={reduced ? INSTANT_TRANSITION : SPRING_GENTLE}
            className="mt-2"
          >
            {children}
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  );
}

export function Kbd({ children }: { children: ReactNode }) {
  return (
    <kbd className="inline-flex items-center justify-center h-[19px] px-1.5 rounded-[5px] bg-[var(--bg-control)] border border-[var(--border)] text-[10.5px] font-semibold text-[var(--text-muted)] leading-none select-none shrink-0">
      {children}
    </kbd>
  );
}
