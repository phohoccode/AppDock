import {
  forwardRef,
  useId,
  useState,
  type InputHTMLAttributes,
  type KeyboardEvent,
  type ReactNode,
} from 'react';
import { Check, ChevronRight, Copy, Loader2, Minus, Search, X } from 'lucide-react';
import { AnimatePresence, motion } from 'motion/react';
import { INSTANT_TRANSITION, SPRING_GENTLE, SPRING_SNAPPY } from '../lib/motion';
import { useAppStore } from '../store/useAppStore';

export const APPLE_SPRING = SPRING_SNAPPY;

interface ButtonProps extends React.ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: 'primary' | 'secondary' | 'danger' | 'ghost' | 'toggle' | 'link';
  size?: 'default' | 'compact';
  active?: boolean;
  loading?: boolean;
  icon?: ReactNode;
  children?: ReactNode;
}

export const AppleButton = forwardRef<HTMLButtonElement, ButtonProps>(function AppleButton(
  {
    variant = 'secondary',
    size = 'default',
    active = false,
    loading = false,
    icon,
    children,
    className = '',
    disabled,
    ...rest
  },
  ref,
) {
  const isDisabled = Boolean(disabled || loading);
  const spinnerSize = size === 'compact' ? 12.5 : 14;
  const resolvedIcon = loading ? (
    <Loader2 size={spinnerSize} className="animate-spin" />
  ) : (
    icon
  );

  if (variant === 'link') {
    const linkHeightCls =
      size === 'compact'
        ? 'h-[var(--control-h-sm)] px-2.5 text-[12.5px]'
        : 'h-[var(--control-h-md)] px-3 text-[13px]';
    return (
      <button
        ref={ref}
        type="button"
        disabled={isDisabled}
        aria-busy={loading || undefined}
        className={`inline-flex items-center justify-center gap-1.5 ${linkHeightCls} rounded-full font-medium leading-none whitespace-nowrap text-[var(--accent-text)] hover:bg-[var(--accent-soft)] transition-[background-color,color,transform] duration-150 ease-out cursor-pointer disabled:opacity-45 disabled:cursor-not-allowed active:scale-[0.965] ${className}`}
        {...rest}
      >
        {resolvedIcon && (
          <span className="inline-flex items-center justify-center shrink-0">{resolvedIcon}</span>
        )}
        {children && <span className="inline-flex items-center leading-none">{children}</span>}
      </button>
    );
  }

  const heightCls =
    size === 'compact'
      ? 'h-[var(--control-h-sm)] px-3 text-[12.5px]'
      : 'h-[var(--control-h-md)] px-3.5 text-[13px]';
  const base = `inline-flex items-center justify-center gap-1.5 ${heightCls} rounded-full font-medium leading-none whitespace-nowrap transition-[background-color,border-color,color,box-shadow,transform] duration-150 ease-out cursor-pointer disabled:opacity-45 disabled:cursor-not-allowed active:scale-[0.965] focus-visible:outline-none`;

  let style = '';
  if (variant === 'primary') {
    style =
      'bg-[var(--accent)] text-white hover:bg-[var(--accent-hover)] border border-transparent shadow-[inset_0_1px_0_rgba(255,255,255,0.16)] focus-visible:shadow-[0_0_0_3px_var(--focus-halo)]';
  } else if (variant === 'danger') {
    style =
      'bg-[var(--danger-soft)] text-[var(--danger)] border border-[var(--danger-border)] hover:bg-[var(--danger-hover)] focus-visible:shadow-[0_0_0_3px_var(--focus-halo-danger)]';
  } else if (variant === 'toggle') {
    style = active
      ? 'bg-[var(--accent-soft)] text-[var(--accent-text)] border border-[var(--accent-border)] focus-visible:shadow-[0_0_0_3px_var(--focus-halo)]'
      : 'bg-transparent text-[var(--text-secondary)] border border-[var(--border)] hover:bg-[var(--bg-control)] hover:text-[var(--text-primary)] focus-visible:shadow-[0_0_0_3px_var(--focus-halo)]';
  } else if (variant === 'ghost') {
    style =
      'bg-transparent text-[var(--text-muted)] border border-transparent hover:bg-[var(--bg-control)] hover:text-[var(--text-primary)] focus-visible:shadow-[0_0_0_3px_var(--focus-halo)]';
  } else {
    style =
      'bg-[var(--bg-control)] text-[var(--text-primary)] border border-[var(--border)] shadow-[var(--shadow-control)] hover:bg-[var(--bg-control-hover)] hover:border-[var(--border-strong)] focus-visible:shadow-[0_0_0_3px_var(--focus-halo)]';
  }

  return (
    <button
      ref={ref}
      type="button"
      disabled={isDisabled}
      aria-busy={loading || undefined}
      className={`${base} ${style} ${className}`}
      {...rest}
    >
      {resolvedIcon && (
        <span className="inline-flex items-center justify-center shrink-0">{resolvedIcon}</span>
      )}
      {children && <span className="inline-flex items-center leading-none">{children}</span>}
    </button>
  );
});

/**
 * Precision borderless / subtle icon button for toolbar and chrome utilities.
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
  const dim =
    size === 'sm'
      ? 'h-[var(--control-h-sm)] w-[var(--control-h-sm)]'
      : 'h-[var(--control-h-md)] w-[var(--control-h-md)]';
  const stateCls = danger
    ? 'text-[var(--text-muted)] hover:bg-[var(--danger)] hover:text-white'
    : active
      ? 'bg-[var(--accent-soft)] text-[var(--accent-text)]'
      : 'text-[var(--text-muted)] hover:bg-[var(--bg-control)] hover:text-[var(--text-primary)]';
  return (
    <button
      ref={ref}
      type="button"
      className={`${dim} rounded-full inline-flex items-center justify-center ${stateCls} transition-colors duration-100 cursor-pointer disabled:opacity-45 disabled:cursor-not-allowed active:scale-[0.95] shrink-0 ${className}`}
      {...rest}
    >
      {children}
    </button>
  );
});

/**
 * Precision custom checkbox (crisp 15-16px geometric frame, indigo fill).
 */
export function AppleCheckbox({
  checked,
  indeterminate = false,
  onChange,
  label,
  ariaLabel,
  title,
  disabled = false,
  size = 'md',
  tone = 'accent',
  align = 'center',
  className = '',
}: {
  checked: boolean;
  indeterminate?: boolean;
  onChange: (checked: boolean) => void;
  label?: ReactNode;
  ariaLabel?: string;
  title?: string;
  disabled?: boolean;
  size?: 'sm' | 'md';
  tone?: 'accent' | 'danger' | 'warning';
  align?: 'center' | 'start';
  className?: string;
}) {
  const boxDim = size === 'sm' ? 'w-[15px] h-[15px]' : 'w-[16px] h-[16px]';
  const iconSize = size === 'sm' ? 10.5 : 11.5;
  const active = checked || indeterminate;

  const checkedBg =
    tone === 'danger'
      ? 'bg-[var(--danger)] border-transparent'
      : tone === 'warning'
        ? 'bg-[var(--warning)] border-transparent'
        : 'bg-[var(--accent)] border-transparent';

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
        aria-checked={indeterminate && !checked ? 'mixed' : checked}
        aria-label={!label ? ariaLabel : undefined}
        onChange={(e) => onChange(e.target.checked)}
        className="peer sr-only"
      />
      <span
        aria-hidden="true"
        className={`${boxDim} rounded-[4px] border inline-flex items-center justify-center transition-[background-color,border-color,box-shadow,transform] duration-100 ${focusRing} peer-active:scale-[0.93] ${
          active
            ? checkedBg
            : 'bg-[var(--checkbox-bg)] border-[var(--checkbox-border)] hover:border-[var(--checkbox-border-hover)]'
        } ${disabled ? 'opacity-45' : ''}`}
      >
        {indeterminate && !checked ? (
          <Minus size={iconSize} strokeWidth={3} className="text-white" />
        ) : (
          <Check
            size={iconSize}
            strokeWidth={2.9}
            className={`text-white transition-[opacity,transform] duration-100 ${
              checked ? 'opacity-100 scale-100' : 'opacity-0 scale-75'
            }`}
          />
        )}
      </span>
    </span>
  );

  if (!label) {
    return (
      <label
        title={title}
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
      title={title}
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
 * Precision Pill Toggle Switch (34x19px track + 15px spring thumb).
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
        className={`relative inline-flex items-center w-[34px] h-[19px] p-[2px] rounded-full shrink-0 transition-colors duration-120 cursor-pointer disabled:cursor-not-allowed focus-visible:outline-none focus-visible:shadow-[0_0_0_3px_var(--focus-halo)] ${
          checked
            ? 'bg-[var(--accent)]'
            : 'bg-[var(--switch-track)] hover:bg-[var(--switch-track-hover)]'
        }`}
      >
        <motion.span
          aria-hidden="true"
          animate={{ x: checked ? 15 : 0 }}
          transition={reduced ? INSTANT_TRANSITION : SPRING_SNAPPY}
          className="block w-[15px] h-[15px] rounded-full bg-[var(--switch-thumb)] shadow-[var(--switch-thumb-shadow)]"
        />
      </button>
    </div>
  );
}

/**
 * Precision Recessed Input (32px height, crisp border, subtle indigo focus ring).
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
      className={`apple-input-shell h-[var(--control-h-md)] flex items-center gap-2 px-3 rounded-[var(--radius-input)] ${containerClassName}`}
    >
      {leadingIcon && <span className="text-[var(--text-muted)] shrink-0 inline-flex">{leadingIcon}</span>}
      <input
        ref={ref}
        value={value}
        className={`w-full min-w-0 bg-transparent text-[var(--text-primary)] placeholder:text-[var(--text-tertiary)] focus:outline-none ${
          mono ? 'font-mono-code text-[12.5px] tabular-nums' : 'text-[13px]'
        } ${className}`}
        {...rest}
      />
      {onClear && hasValue && (
        <button
          type="button"
          aria-label={clearAriaLabel}
          onClick={onClear}
          className="w-[16px] h-[16px] rounded-full bg-[var(--bg-control)] hover:bg-[var(--bg-control-hover)] text-[var(--text-muted)] hover:text-[var(--text-primary)] inline-flex items-center justify-center cursor-pointer transition-colors shrink-0"
        >
          <X size={10} strokeWidth={2.4} />
        </button>
      )}
      {trailingSlot}
    </div>
  );
});

/**
 * Raycast-inspired Precision Search Field (32px, Search icon, clear pill, Ctrl K keycap).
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
      leadingIcon={<Search size={14} strokeWidth={1.8} />}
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
      } items-center h-[var(--control-h-md)] p-[2px] rounded-[var(--radius-seg)] bg-[var(--bg-control)] border border-[var(--hairline)] gap-0.5`}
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
            className={`relative h-full px-3 rounded-full text-[12.5px] font-medium leading-none whitespace-nowrap cursor-pointer transition-colors inline-flex items-center justify-center ${
              fullWidth ? 'flex-1' : ''
            } ${
              active
                ? 'text-[var(--text-primary)] font-semibold'
                : 'text-[var(--text-muted)] hover:text-[var(--text-primary)]'
            }`}
          >
            {active && (
              <motion.span
                layoutId={reduced ? undefined : layoutId}
                transition={reduced ? INSTANT_TRANSITION : SPRING_SNAPPY}
                className="absolute inset-0 rounded-full bg-[var(--bg-card-elevated)] border border-[var(--border)] shadow-[var(--shadow-thumb)]"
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
  title,
  className = '',
}: {
  label: string;
  tone?: 'neutral' | 'accent' | 'success' | 'warning' | 'danger' | 'expert';
  title?: string;
  className?: string;
}) {
  const palette: Record<string, string> = {
    neutral: 'bg-[var(--bg-control)] text-[var(--text-muted)] border border-transparent',
    accent: 'bg-[var(--accent-soft)] text-[var(--accent-text)] border border-transparent',
    success: 'bg-[var(--success-soft)] text-[var(--success)] border border-transparent',
    warning: 'bg-[var(--warning-soft)] text-[var(--warning)] border border-transparent',
    danger: 'bg-[var(--danger-soft)] text-[var(--danger)] border border-transparent',
    expert: 'bg-[var(--warning-soft)] text-[var(--expert)] border border-transparent',
  };
  return (
    <span
      title={title}
      className={`inline-flex items-center justify-center h-[20px] px-2 rounded-[var(--radius-badge)] text-[11.5px] font-medium leading-none whitespace-nowrap shrink-0 ${palette[tone]} ${className}`}
    >
      <span>{label}</span>
    </span>
  );
}

export function AppleCard({
  children,
  padded = true,
  className = '',
}: {
  children: ReactNode;
  padded?: boolean;
  className?: string;
}) {
  return (
    <section
      className={`rounded-[var(--radius-card)] bg-[var(--bg-card)] border border-[var(--border)] ${
        padded ? 'p-4' : ''
      } ${className}`}
    >
      {children}
    </section>
  );
}

export function FormRow({
  label,
  children,
}: {
  label: string;
  labelWidth?: number;
  children: ReactNode;
}) {
  return (
    <div className="flex flex-wrap items-center justify-between gap-3 min-h-[var(--control-h-md)]">
      <div className="type-body font-medium text-[var(--text-primary)] shrink-0">
        {label}
      </div>
      <div className="flex items-center justify-end gap-2 shrink-0">{children}</div>
    </div>
  );
}

export function AppleDisclosure({
  title,
  open,
  onToggle,
  children,
  className = '',
  titleClassName = 'type-subheadline font-medium text-[var(--text-muted)] hover:text-[var(--text-primary)]',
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
          <ChevronRight size={13.5} />
        </motion.span>
        <span>{title}</span>
      </button>
      <AnimatePresence initial={false}>
        {open && (
          <motion.div
            key="disclosure-body"
            initial={reduced ? false : { opacity: 0, y: -3 }}
            animate={{ opacity: 1, y: 0 }}
            exit={reduced ? undefined : { opacity: 0, y: -3 }}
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

export function AppleProgressBar({
  percent,
  height = 4,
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
      className={`w-full rounded-full bg-[var(--bg-control)] overflow-hidden ${className}`}
    >
      <motion.div
        initial={false}
        animate={{ scaleX: clamped / 100 }}
        transition={reduced ? INSTANT_TRANSITION : SPRING_GENTLE}
        style={{ transformOrigin: 'left center' }}
        className="h-full w-full rounded-full bg-[var(--accent-bright)]"
      />
    </div>
  );
}

export function Kbd({ children }: { children: ReactNode }) {
  return (
    <kbd className="inline-flex items-center justify-center h-[19px] px-1.5 rounded-[4px] bg-[var(--bg-control)] border border-[var(--border)] font-mono-code text-[10.5px] text-[var(--text-muted)] leading-none select-none shrink-0">
      {children}
    </kbd>
  );
}

export function AdbCommandBlock({
  commands,
  prefix = 'adb shell ',
  copyLabel,
  copiedLabel,
  onCopied,
  onCopyFailed,
}: {
  commands: string[];
  prefix?: string;
  copyLabel: string;
  copiedLabel: string;
  onCopied?: () => void;
  onCopyFailed?: () => void;
}) {
  const [copied, setCopied] = useState(false);
  const formatted = commands.map((cmd) => (prefix && !cmd.startsWith(prefix) ? `${prefix}${cmd}` : cmd));
  const payload = formatted.join('\n');

  const handleCopy = async () => {
    try {
      if (!navigator.clipboard?.writeText) {
        throw new Error('Clipboard API unavailable');
      }
      await navigator.clipboard.writeText(payload);
      setCopied(true);
      onCopied?.();
      window.setTimeout(() => setCopied(false), 1800);
    } catch {
      onCopyFailed?.();
    }
  };

  return (
    <div className="rounded-[var(--radius-inner)] bg-[var(--bg-shell)] border border-[var(--border)] p-2.5 flex items-start gap-2.5">
      <div className="flex-1 min-w-0 font-mono-code text-[11.5px] text-[var(--text-secondary)] break-all flex flex-col gap-1 py-0.5 select-text">
        {formatted.map((line, idx) => (
          <code key={`${idx}-${line}`} className="leading-relaxed">
            {line}
          </code>
        ))}
      </div>
      <AppleButton
        variant={copied ? 'toggle' : 'secondary'}
        active={copied}
        size="compact"
        icon={copied ? <Check size={12.5} /> : <Copy size={12.5} className="text-[var(--text-muted)]" />}
        onClick={() => void handleCopy()}
        className="shrink-0"
      >
        {copied ? copiedLabel : copyLabel}
      </AppleButton>
    </div>
  );
}
