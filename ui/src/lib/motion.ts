/**
 * Calibrated Modern Precision UI Motion Presets.
 * Fast, purposeful, GPU-composited (transform / opacity only):
 * - Hover/micro-feedback: 100–120ms
 * - State transition: 120–160ms
 * - Popover / modal: 150–180ms
 */

export const SPRING_SNAPPY = {
  type: 'spring' as const,
  stiffness: 620,
  damping: 42,
  mass: 0.55,
};

export const SPRING_SHEET = {
  type: 'spring' as const,
  stiffness: 480,
  damping: 38,
  mass: 0.75,
};

export const SPRING_GENTLE = {
  type: 'spring' as const,
  stiffness: 380,
  damping: 34,
  mass: 0.8,
};

export const TRANSITION_FAST_FADE = {
  duration: 0.14,
  ease: [0.16, 1, 0.3, 1] as const,
};

export const INSTANT_TRANSITION = {
  duration: 0,
};
