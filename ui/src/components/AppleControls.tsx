import type { ReactNode } from 'react';
import { motion } from 'motion/react';
import { useAppStore } from '../store/useAppStore';

export const APPLE_SPRING = {
  type: 'spring' as const,
  stiffness: 520,
  damping: 38,
  mass: 0.7,
};

interface ButtonProps extends React.ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: 'primary' | 'secondary' | 'danger' | 'ghost' | 'toggle';
  active?: boolean;
  icon?: ReactNode;
  children?: ReactNode;
}

export function AppleButton({
  variant = 'secondary',
  active = false,
  icon,
  children,
  className = '',
  disabled,
  ...rest
}: ButtonProps) {
  const base =
    'inline-flex items-center justify-center gap-1.5 h-[34px] px-3 rounded-[8px] text-[13.5px] font-semibold leading-none whitespace-nowrap transition-colors duration-150 cursor-pointer disabled:opacity-45 disabled:cursor-not-allowed active:scale-[0.98]';

  let style = '';
  if (variant === 'primary') {
    style = 'bg-[var(--accent)] text-white hover:bg-[var(--accent-hover)] border border-transparent shadow-xs';
  } else if (variant === 'danger') {
    style =
      'bg-[var(--danger-soft)] text-[var(--danger)] border border-[color-mix(in_srgb,var(--danger)_35%,transparent)] hover:brightness-95';
  } else if (variant === 'toggle') {
    style = active
      ? 'bg-[var(--accent-soft)] text-[var(--accent)] border border-[color-mix(in_srgb,var(--accent)_45%,transparent)]'
      : 'bg-[var(--bg-card)] text-[var(--text-primary)] border border-[var(--border)] hover:bg-[var(--bg-control)]';
  } else if (variant === 'ghost') {
    style = 'bg-transparent text-[var(--text-muted)] hover:bg-[var(--bg-control)] hover:text-[var(--text-primary)]';
  } else {
    style =
      'bg-[var(--bg-card)] text-[var(--text-primary)] border border-[var(--border)] hover:bg-[var(--bg-control)]';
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
  return (
    <div
      role="tablist"
      aria-label={ariaLabel}
      className="inline-flex items-center h-[34px] p-[3px] rounded-[9px] bg-[var(--bg-control)] gap-0.5 shrink-0"
    >
      {options.map((opt) => {
        const active = opt.value === value;
        return (
          <button
            key={opt.value}
            type="button"
            role="tab"
            aria-selected={active}
            onClick={() => !active && onChange(opt.value)}
            className={`relative h-[28px] px-2.5 rounded-[6px] text-[13px] font-semibold leading-none whitespace-nowrap cursor-pointer transition-colors ${
              active ? 'text-[var(--text-primary)]' : 'text-[var(--text-muted)] hover:text-[var(--text-primary)]'
            }`}
          >
            {active && (
              <motion.span
                layoutId={reduced ? undefined : layoutId}
                transition={reduced ? { duration: 0 } : APPLE_SPRING}
                className="absolute inset-0 rounded-[6px] bg-[var(--bg-card)] border border-[var(--border)] shadow-xs"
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
    expert: 'bg-[var(--warning-soft)] text-[#c2410c] dark:text-[#ff9f0a]',
  };
  return (
    <span
      className={`inline-flex items-center justify-center h-[22px] px-2 rounded-[6px] text-[11.5px] font-semibold leading-none whitespace-nowrap shrink-0 ${palette[tone]} ${className}`}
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
      className={`rounded-[12px] bg-[var(--bg-card)] border border-[var(--border)] p-4 shadow-[var(--shadow-card)] ${className}`}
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
        className="text-[14px] font-semibold text-[var(--text-muted)] shrink-0"
      >
        {label}
      </div>
      <div className="flex items-center gap-2 flex-1 min-w-[200px]">{children}</div>
    </div>
  );
}
