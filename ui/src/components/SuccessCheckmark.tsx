import { motion } from 'motion/react';
import { INSTANT_TRANSITION, SPRING_SNAPPY } from '../lib/motion';
import { useAppStore } from '../store/useAppStore';

const BURST_ANGLES = [0, 60, 120, 180, 240, 300];

export function SuccessCheckmark({
  size = 'lg',
  className = '',
}: {
  size?: 'sm' | 'lg';
  className?: string;
}) {
  const reduced = useAppStore((s) => s.reducedEffects);

  if (size === 'sm') {
    return (
      <span
        aria-hidden="true"
        className={`relative inline-flex items-center justify-center w-[18px] h-[18px] shrink-0 ${className}`}
      >
        <motion.span
          initial={reduced ? false : { scale: 0.6, opacity: 0 }}
          animate={{ scale: 1, opacity: 1 }}
          transition={reduced ? INSTANT_TRANSITION : SPRING_SNAPPY}
          className="w-[18px] h-[18px] rounded-full bg-[var(--success)] flex items-center justify-center"
        >
          <svg viewBox="0 0 20 20" width={12} height={12} fill="none">
            <motion.path
              d="M4.5 10.5 L8.2 14.2 L15.5 6.5"
              stroke="#ffffff"
              strokeWidth={2.5}
              strokeLinecap="round"
              strokeLinejoin="round"
              initial={reduced ? false : { pathLength: 0 }}
              animate={{ pathLength: 1 }}
              transition={
                reduced
                  ? INSTANT_TRANSITION
                  : { duration: 0.28, delay: 0.06, ease: [0.16, 1, 0.3, 1] }
              }
            />
          </svg>
        </motion.span>
      </span>
    );
  }

  return (
    <div
      aria-hidden="true"
      className={`relative inline-flex items-center justify-center w-[68px] h-[68px] shrink-0 ${className}`}
    >
      {/* Subtle outward emerald halo pulse */}
      {!reduced && (
        <motion.span
          initial={{ scale: 0.72, opacity: 0.42 }}
          animate={{ scale: 1.32, opacity: 0 }}
          transition={{ duration: 0.58, ease: [0.16, 1, 0.3, 1] }}
          className="absolute inset-[6px] rounded-full border-2 border-[var(--success)] pointer-events-none"
        />
      )}

      {/* Minimalist radial burst dots */}
      {!reduced &&
        BURST_ANGLES.map((deg, idx) => {
          const rad = (deg * Math.PI) / 180;
          const tx = Math.cos(rad) * 34;
          const ty = Math.sin(rad) * 34;
          return (
            <motion.span
              key={deg}
              initial={{ x: 0, y: 0, scale: 0.4, opacity: 0.9 }}
              animate={{ x: tx, y: ty, scale: 0, opacity: 0 }}
              transition={{
                duration: 0.52,
                delay: 0.08 + idx * 0.015,
                ease: [0.16, 1, 0.3, 1],
              }}
              className="absolute w-[5px] h-[5px] rounded-full bg-[var(--success)] pointer-events-none"
            />
          );
        })}

      {/* Solid emerald badge with spring pop & SVG stroke-draw checkmark */}
      <motion.div
        initial={reduced ? false : { scale: 0.55, opacity: 0 }}
        animate={{ scale: 1, opacity: 1 }}
        transition={reduced ? INSTANT_TRANSITION : SPRING_SNAPPY}
        className="w-[54px] h-[54px] rounded-full bg-[var(--success)] flex items-center justify-center"
      >
        <svg viewBox="0 0 56 56" width={36} height={36} fill="none">
          <motion.path
            d="M14.5 29.5 L24 39 L42.5 19.5"
            stroke="#ffffff"
            strokeWidth={5}
            strokeLinecap="round"
            strokeLinejoin="round"
            initial={reduced ? false : { pathLength: 0, opacity: 0.6 }}
            animate={{ pathLength: 1, opacity: 1 }}
            transition={
              reduced
                ? INSTANT_TRANSITION
                : { duration: 0.36, delay: 0.1, ease: [0.16, 1, 0.3, 1] }
            }
          />
        </svg>
      </motion.div>
    </div>
  );
}

/**
 * Animated Error X badge: spring pop, sequential SVG cross-draw, subtle macOS-style horizontal shake,
 * and expanding red halo pulse. GPU-composited and respects `reducedEffects`.
 */
export function ErrorCrossmark({
  size = 'lg',
  className = '',
}: {
  size?: 'sm' | 'lg';
  className?: string;
}) {
  const reduced = useAppStore((s) => s.reducedEffects);

  if (size === 'sm') {
    return (
      <span
        aria-hidden="true"
        data-status-icon="error"
        className={`relative inline-flex items-center justify-center w-[18px] h-[18px] shrink-0 ${className}`}
      >
        <motion.span
          initial={reduced ? false : { scale: 0.6, opacity: 0 }}
          animate={reduced ? { scale: 1, opacity: 1 } : { scale: 1, opacity: 1, x: [0, -2.5, 2, -1, 0] }}
          transition={
            reduced
              ? INSTANT_TRANSITION
              : {
                  scale: SPRING_SNAPPY,
                  opacity: { duration: 0.14 },
                  x: { duration: 0.24, delay: 0.08, ease: 'easeOut' },
                }
          }
          className="w-[18px] h-[18px] rounded-full bg-[var(--danger)] flex items-center justify-center"
        >
          <svg viewBox="0 0 20 20" width={11} height={11} fill="none">
            <motion.path
              d="M5.5 5.5 L14.5 14.5"
              stroke="#ffffff"
              strokeWidth={2.5}
              strokeLinecap="round"
              initial={reduced ? false : { pathLength: 0 }}
              animate={{ pathLength: 1 }}
              transition={
                reduced
                  ? INSTANT_TRANSITION
                  : { duration: 0.18, delay: 0.06, ease: [0.16, 1, 0.3, 1] }
              }
            />
            <motion.path
              d="M14.5 5.5 L5.5 14.5"
              stroke="#ffffff"
              strokeWidth={2.5}
              strokeLinecap="round"
              initial={reduced ? false : { pathLength: 0 }}
              animate={{ pathLength: 1 }}
              transition={
                reduced
                  ? INSTANT_TRANSITION
                  : { duration: 0.18, delay: 0.14, ease: [0.16, 1, 0.3, 1] }
              }
            />
          </svg>
        </motion.span>
      </span>
    );
  }

  return (
    <div
      aria-hidden="true"
      data-status-icon="error"
      className={`relative inline-flex items-center justify-center w-[68px] h-[68px] shrink-0 ${className}`}
    >
      {!reduced && (
        <motion.span
          initial={{ scale: 0.72, opacity: 0.4 }}
          animate={{ scale: 1.3, opacity: 0 }}
          transition={{ duration: 0.54, ease: [0.16, 1, 0.3, 1] }}
          className="absolute inset-[6px] rounded-full border-2 border-[var(--danger)] pointer-events-none"
        />
      )}

      <motion.div
        initial={reduced ? false : { scale: 0.58, opacity: 0 }}
        animate={reduced ? { scale: 1, opacity: 1 } : { scale: 1, opacity: 1, x: [0, -5, 4, -2, 0] }}
        transition={
          reduced
            ? INSTANT_TRANSITION
            : {
                scale: SPRING_SNAPPY,
                opacity: { duration: 0.16 },
                x: { duration: 0.26, delay: 0.12, ease: 'easeOut' },
              }
        }
        className="w-[54px] h-[54px] rounded-full bg-[var(--danger)] flex items-center justify-center"
      >
        <svg viewBox="0 0 56 56" width={34} height={34} fill="none">
          <motion.path
            d="M18 18 L38 38"
            stroke="#ffffff"
            strokeWidth={5}
            strokeLinecap="round"
            initial={reduced ? false : { pathLength: 0, opacity: 0.6 }}
            animate={{ pathLength: 1, opacity: 1 }}
            transition={
              reduced
                ? INSTANT_TRANSITION
                : { duration: 0.22, delay: 0.08, ease: [0.16, 1, 0.3, 1] }
            }
          />
          <motion.path
            d="M38 18 L18 38"
            stroke="#ffffff"
            strokeWidth={5}
            strokeLinecap="round"
            initial={reduced ? false : { pathLength: 0, opacity: 0.6 }}
            animate={{ pathLength: 1, opacity: 1 }}
            transition={
              reduced
                ? INSTANT_TRANSITION
                : { duration: 0.22, delay: 0.16, ease: [0.16, 1, 0.3, 1] }
            }
          />
        </svg>
      </motion.div>
    </div>
  );
}

/**
 * Animated Warning / Partial badge: spring pop, SVG exclamation stroke-draw, and subtle amber halo.
 */
export function WarningBadgeMotion({ className = '' }: { className?: string }) {
  const reduced = useAppStore((s) => s.reducedEffects);

  return (
    <div
      aria-hidden="true"
      data-status-icon="partial"
      className={`relative inline-flex items-center justify-center w-[68px] h-[68px] shrink-0 ${className}`}
    >
      {!reduced && (
        <motion.span
          initial={{ scale: 0.74, opacity: 0.38 }}
          animate={{ scale: 1.28, opacity: 0 }}
          transition={{ duration: 0.54, ease: [0.16, 1, 0.3, 1] }}
          className="absolute inset-[6px] rounded-full border-2 border-[var(--warning)] pointer-events-none"
        />
      )}

      <motion.div
        initial={reduced ? false : { scale: 0.58, opacity: 0 }}
        animate={{ scale: 1, opacity: 1 }}
        transition={reduced ? INSTANT_TRANSITION : SPRING_SNAPPY}
        className="w-[54px] h-[54px] rounded-full bg-[var(--warning-soft)] border-2 border-[var(--warning-border)] flex items-center justify-center"
      >
        <svg viewBox="0 0 56 56" width={34} height={34} fill="none">
          <motion.path
            d="M28 16 L28 31"
            stroke="var(--warning)"
            strokeWidth={5}
            strokeLinecap="round"
            initial={reduced ? false : { pathLength: 0 }}
            animate={{ pathLength: 1 }}
            transition={
              reduced
                ? INSTANT_TRANSITION
                : { duration: 0.24, delay: 0.08, ease: [0.16, 1, 0.3, 1] }
            }
          />
          <motion.circle
            cx="28"
            cy="39.5"
            r="2.8"
            fill="var(--warning)"
            initial={reduced ? false : { scale: 0, opacity: 0 }}
            animate={{ scale: 1, opacity: 1 }}
            transition={
              reduced
                ? INSTANT_TRANSITION
                : { duration: 0.16, delay: 0.22, ease: [0.16, 1, 0.3, 1] }
            }
          />
        </svg>
      </motion.div>
    </div>
  );
}
