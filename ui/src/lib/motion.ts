/**
 * Calibrated Apple HIG Spring Physics Presets.
 * All animations animate GPU-composited properties (transform / opacity) only,
 * and respect global <MotionConfig reducedMotion={...}> + reducedEffects toggle.
 */

export const SPRING_SNAPPY = {
  type: 'spring' as const,
  stiffness: 560,
  damping: 38,
  mass: 0.65,
};

export const SPRING_SHEET = {
  type: 'spring' as const,
  stiffness: 420,
  damping: 34,
  mass: 0.85,
};

export const SPRING_GENTLE = {
  type: 'spring' as const,
  stiffness: 300,
  damping: 30,
  mass: 0.9,
};

export const TRANSITION_FAST_FADE = {
  duration: 0.14,
  ease: [0.22, 1, 0.36, 1] as const,
};

export const INSTANT_TRANSITION = {
  duration: 0,
};
