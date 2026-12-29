import {
  forwardRef,
  useId,
  type InputHTMLAttributes,
  type KeyboardEvent,
  type ReactNode,
} from 'react';
import { Check, ChevronRight, Search, X } from 'lucide-react';
import { AnimatePresence, motion } from 'motion/react';
import { INSTANT_TRANSITION, SPRING_GENTLE, SPRING_SNAPPY } from '../lib/motion';
import { useAppStore } from '../store/useAppStore';

export const APPLE_SPRING = SPRING_SNAPPY;

interface ButtonProps extends React.ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: 'primary' | 'secondary' | 'danger' | 'ghost' | 'toggle' | 'link';
  size?: 'default' | 'compact';
  active?: boolean;
  icon?: ReactNode;
  children?: ReactNode;
}

export const AppleButton = forwardRef<HTMLButtonElement, ButtonProps>(function AppleButton(
  {
    variant = 'secondary',
    size = 'default',
    active = false,
    icon,
    children,
    className = '',
    disabled,
    ...rest
  },
  ref,
) {
  if (variant === 'link') {
    return (
      <button
        ref={ref}
        type="button"
        disabled={disabled}
        className={`inline-flex items-center justify-center gap-1.5 rounded-[var(--radius-badge)] px-2 py-1 text-[13px] font-semibold leading-none text-[var(--accent)] hover:bg-[var(--accent-soft)]/70 transition-colors duration-150 cursor-pointer disabled:opacity-45 disabled:cursor-not-allowed active:scale-[0.98] ${className}`}
        {...rest}
      >
        {icon && <span className="inline-flex items-center justify-center shrink-0">{icon}</span>}
        {children && <span className="inline-flex items-center leading-none">{children}</span>}
      </button>
    );
  }

  const heightCls =
    size === 'compact' ? 'h-[30px] px-2.5 text-[12.5px]' : 'h-[34px] px-3 text-[13.5px]';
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
    <button
      ref={ref}
      type="button"
      disabled={disabled}
      className={`${base} ${style} ${className}`}
      {...rest}
    >
      {icon && <span className="inline-flex items-center justify-center shrink-0">{icon}</span>}
      {children && <span className="inline-flex items-center leading-none">{children}</span>}
    </button>
  );
});

/**
 * Standardized Apple Icon Button for close, dismiss, and utility icon actions.
 */
export const AppleIconButton = forwardRef<
  HTMLButtonElement,
  React.ButtonHTMLAttributes<HTMLButtonElement> & {
    size?: 'sm' | 'default';
    danger?: boolean;
    active?: boolean;
  }
>(function AppleIconButton(
  { size = 'default', danger = false, active = false, className = '', children, ...rest },
  ref,
) {
  const dim = size === 'sm' ? 'h-[26px] w-[26px]' : 'h-[30px] w-[30px]';
  const stateCls = danger
    ? 'text-[var(--text-muted)] hover:bg-[var(--danger)] hover:text-white'
    : active
      ? 'bg-[var(--accent-soft)] text-[var(--accent)] border border-[color-mix(in_srgb,var(--accent)_35%,transparent)]'
      : 'text-[var(--text-muted)] hover:bg-[var(--bg-control)] hover:text-[var(--text-primary)]';
  return (
    <button
      ref={ref}
      type="button"
      className={`${dim} rounded-[var(--radius-badge)] inline-flex items-center justify-center ${stateCls} transition-colors duration-150 cursor-pointer disabled:opacity-45 disabled:cursor-not-allowed active:scale-[0.95] shrink-0 ${className}`}
      {...rest}
    >
      {children}
    </button>
  );
});

/**
 * Custom Apple HIG Checkbox (zero native browser chrome — recessed dark surface in Dark Mode,
 * Apple Blue/Danger/Warning specular fill when checked, native keyboard/screen-reader accessibility).
 */
export function AppleCheckbox({
  checked,
  onChange,
  label,
  ariaLabel,
  disabled = false,
  size = 'md',
  tone = 'accent',
  align = 'center',
  className = '',
}: {
  checked: boolean;
  onChange: (checked: boolean) => void;
  label?: ReactNode;
  ariaLabel?: string;
  disabled?: boolean;
  size?: 'sm' | 'md';
  tone?: 'accent' | 'danger' | 'warning';
  align?: 'center' | 'start';
  className?: string;
}) {
  const boxDim = size === 'sm' ? 'w-[16px] h-[16px]' : 'w-[17px] h-[17px]';
  const iconSize = size === 'sm' ? 11 : 12;

  const checkedBg =
    tone === 'danger'
      ? 'bg-[var(--danger)] border-transparent shadow-[0_1px_2px_rgba(0,0,0,0.16),inset_0_1px_0_rgba(255,255,255,0.22)]'
      : tone === 'warning'
        ? 'bg-[var(--warning)] border-transparent shadow-[0_1px_2px_rgba(0,0,0,0.16),inset_0_1px_0_rgba(255,255,255,0.22)]'
        : 'bg-[var(--accent)] border-transparent shadow-[0_1px_2px_rgba(0,0,0,0.14),inset_0_1px_0_rgba(255,255,255,0.25)]';

  const focusRing =
    tone === 'danger'
      ? 'peer-focus-visible:shadow-[0_0_0_3px_var(--focus-halo-danger)]'
      : 'peer-focus-visible:shadow-[0_0_0_3px_var(--focus-halo)]';

  const boxEl = (
    <span className="relative inline-flex items-center justify-center shrink-0">
      <input
        type="checkbox"
        checked={checked}
        disabled={disabled}
        aria-label={!label ? ariaLabel : undefined}
        onChange={(e) => onChange(e.target.checked)}
        className="peer sr-only"
      />
      <span
        aria-hidden="true"
        className={`${boxDim} rounded-[5px] border inline-flex items-center justify-center transition-[background-color,border-color,box-shadow,transform] duration-100 ${focusRing} peer-active:scale-[0.93] ${
          checked
            ? checkedBg
            : 'bg-[var(--checkbox-bg)] border-[var(--checkbox-border)] hover:border-[var(--checkbox-border-hover)] shadow-[var(--checkbox-shadow)]'
        } ${disabled ? 'opacity-45' : ''}`}
      >
        <Check
          size={iconSize}
          strokeWidth={2.9}
          className={`text-white transition-[opacity,transform] duration-100 ${
            checked ? 'opacity-100 scale-100' : 'opacity-0 scale-75'
          }`}
        />
      </span>
    </span>
  );

  if (!label) {
    return (
      <label
        className={`inline-flex items-center justify-center select-none ${
          disabled ? 'cursor-not-allowed' : 'cursor-pointer'
        } ${className}`}
      >
        {boxEl}
      </label>
    );
  }

  return (
    <label
      className={`inline-flex ${
        align === 'start' ? 'items-start' : 'items-center'
      } gap-2.5 select-none ${disabled ? 'cursor-not-allowed opacity-55' : 'cursor-pointer'} ${className}`}
    >
      <span className={align === 'start' ? 'mt-[2px] inline-flex' : 'inline-flex'}>{boxEl}</span>
      <span className="leading-snug">{label}</span>
    </label>
  );
}

/**
 * macOS System Settings Pill Toggle Switch (36x20px track + 16px spring thumb).
 */
export function AppleSwitch({
  checked,
  onChange,
  label,
  description,
  disabled = false,
  className = '',
}: {
  checked: boolean;
  onChange: (checked: boolean) => void;
  label: string;
  description?: string;
  disabled?: boolean;
  className?: string;
}) {
  const reduced = useAppStore((s) => s.reducedEffects);
  const labelId = useId();

  return (
    <div
      className={`flex items-center justify-between gap-4 py-0.5 ${
        disabled ? 'opacity-50' : ''
      } ${className}`}
    >
      <div
        id={labelId}
        onClick={() => !disabled && onChange(!checked)}
        className={`min-w-0 flex-1 select-none ${disabled ? 'cursor-not-allowed' : 'cursor-pointer'}`}
      >
        <div className="type-body font-medium text-[var(--text-primary)]">{label}</div>
        {description && (
          <div className="type-footnote text-[var(--text-muted)] mt-0.5 leading-snug">
            {description}
          </div>
        )}
      </div>

      <button
        type="button"
        role="switch"
        aria-checked={checked}
        aria-labelledby={labelId}
        disabled={disabled}
        onClick={() => !disabled && onChange(!checked)}
        className={`relative inline-flex items-center w-[36px] h-[20px] p-[2px] rounded-full shrink-0 transition-colors duration-150 cursor-pointer disabled:cursor-not-allowed focus-visible:outline-none focus-visible:shadow-[0_0_0_3px_var(--focus-halo)] ${
          checked
            ? 'bg-[var(--accent)] shadow-[inset_0_1px_1px_rgba(0,0,0,0.12)]'
            : 'bg-[var(--switch-track)] hover:bg-[var(--switch-track-hover)] shadow-[inset_0_1px_2px_rgba(0,0,0,0.12)]'
        }`}
      >
        <motion.span
          aria-hidden="true"
          animate={{ x: checked ? 16 : 0 }}
          transition={reduced ? INSTANT_TRANSITION : SPRING_SNAPPY}
          className="block w-[16px] h-[16px] rounded-full bg-[var(--switch-thumb)] shadow-[var(--switch-thumb-shadow)]"
        />
      </button>
    </div>
  );
}

/**
 * Unified Apple HIG Recessed Text Input (34px height, concentric 8px radius, soft 3px focus halo).
 */
export const AppleInput = forwardRef<
  HTMLInputElement,
  Omit<InputHTMLAttributes<HTMLInputElement>, 'size'> & {
    leadingIcon?: ReactNode;
    trailingSlot?: ReactNode;
    mono?: boolean;
    onClear?: () => void;
    clearAriaLabel?: string;
    containerClassName?: string;
  }
>(function AppleInput(
  {
    leadingIcon,
    trailingSlot,
    mono = false,
    onClear,
    clearAriaLabel = 'Clear',
    containerClassName = '',
    className = '',
    value,
    ...rest
  },
  ref,
) {
  const hasValue = typeof value === 'string' && value.length > 0;
  return (
    <div
      className={`apple-input-shell h-[34px] flex items-center gap-2 px-2.5 rounded-[var(--radius-control)] ${containerClassName}`}
    >
      {leadingIcon && <span className="text-[var(--text-muted)] shrink-0 inline-flex">{leadingIcon}</span>}
      <input
        ref={ref}
        value={value}
        className={`w-full min-w-0 bg-transparent text-[var(--text-primary)] placeholder:text-[var(--text-muted)] focus:outline-none ${
          mono ? 'font-mono-code text-[12.5px] tabular-nums' : 'text-[13.5px]'
        } ${className}`}
        {...rest}
      />
      {onClear && hasValue && (
        <button
          type="button"
          aria-label={clearAriaLabel}
          onClick={onClear}
          className="w-[18px] h-[18px] rounded-full bg-[var(--bg-control)] hover:bg-[var(--bg-control-hover)] text-[var(--text-muted)] hover:text-[var(--text-primary)] inline-flex items-center justify-center cursor-pointer transition-colors shrink-0"
        >
          <X size={11} strokeWidth={2.4} />
        </button>
      )}
      {trailingSlot}
    </div>
  );
});

/**
 * Dedicated Apple Search Field (34px, leading Search glyph, clear pill button, Ctrl K keycap).
 */
export const AppleSearchField = forwardRef<
  HTMLInputElement,
  {
    value: string;
    onChange: (value: string) => void;
    placeholder: string;
    ariaLabel: string;
    clearAriaLabel: string;
    shortcutHint?: string;
    className?: string;
  }
>(function AppleSearchField(
  { value, onChange, placeholder, ariaLabel, clearAriaLabel, shortcutHint, className = '' },
  ref,
) {
  return (
    <AppleInput
      ref={ref}
      type="text"
      value={value}
      onChange={(e) => onChange(e.target.value)}
      placeholder={placeholder}
      aria-label={ariaLabel}
      aria-keyshortcuts={shortcutHint ? 'Control+K' : undefined}
      leadingIcon={<Search size={14} />}
      onClear={() => onChange('')}
      clearAriaLabel={clearAriaLabel}
      trailingSlot={!value && shortcutHint ? <Kbd>{shortcutHint}</Kbd> : undefined}
      containerClassName={className}
    />
  );
});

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
  fullWidth = false,
}: {
  layoutId: string;
  value: T;
  options: SegmentedOption<T>[];
  onChange: (v: T) => void;
  ariaLabel?: string;
  fullWidth?: boolean;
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
      className={`${
        fullWidth ? 'flex w-full' : 'inline-flex shrink-0'
      } items-center h-[34px] p-[3px] rounded-[var(--radius-seg)] bg-[var(--bg-control)] gap-0.5`}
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
              fullWidth ? 'flex-1 inline-flex items-center justify-center' : ''
            } ${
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
  icon,
  title,
  className = '',
}: {
  label: string;
  tone?: 'neutral' | 'accent' | 'success' | 'warning' | 'danger' | 'expert';
  icon?: ReactNode;
  title?: string;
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
      title={title}
      className={`inline-flex items-center justify-center gap-1 h-[22px] px-2 rounded-[var(--radius-badge)] type-caption whitespace-nowrap shrink-0 ${palette[tone]} ${className}`}
    >
      {icon && <span className="inline-flex items-center shrink-0">{icon}</span>}
      <span>{label}</span>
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
  titleClassName = 'type-subheadline font-semibold text-[var(--text-muted)] hover:text-[var(--text-primary)]',
}: {
  title: string;
  open: boolean;
  onToggle: () => void;
  children: ReactNode;
  className?: string;
  titleClassName?: string;
}) {
  const reduced = useAppStore((s) => s.reducedEffects);
  return (
    <div className={className}>
      <button
        type="button"
        aria-expanded={open}
        onClick={onToggle}
        className={`flex items-center gap-1.5 cursor-pointer transition-colors ${titleClassName}`}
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

/**
 * Unified Apple Progress Bar (recessed track + GPU-composited scaleX fill).
 */
export function AppleProgressBar({
  percent,
  height = 7,
  className = '',
}: {
  percent: number;
  height?: number;
  className?: string;
}) {
  const reduced = useAppStore((s) => s.reducedEffects);
  const clamped = Math.min(100, Math.max(0, percent));
  return (
    <div
      style={{ height }}
      className={`w-full rounded-full bg-[var(--bg-control)] shadow-[inset_0_1px_1.5px_rgba(0,0,0,0.08)] overflow-hidden ${className}`}
    >
      <motion.div
        initial={false}
        animate={{ scaleX: clamped / 100 }}
        transition={reduced ? INSTANT_TRANSITION : SPRING_GENTLE}
        style={{ transformOrigin: 'left center' }}
        className="h-full w-full rounded-full bg-[var(--accent)]"
      />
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
