/**
 * Calibrated Fluid Desktop Motion Presets.
 * Smooth, responsive, GPU-composited (transform / opacity only):
 * - Snappy controls / popovers / toasts: fluid ~200ms spring
 * - Modals / sheets: silky ~260ms spring with subtle natural deceleration
 * - Page / tab / section switches: 220ms Apple-style ease-out cubic bezier
 */

export const SPRING_SNAPPY = {
  type: 'spring' as const,
  stiffness: 380,
  damping: 28,
  mass: 0.72,
};

export const SPRING_SHEET = {
  type: 'spring' as const,
  stiffness: 300,
  damping: 26,
  mass: 0.85,
};

export const SPRING_GENTLE = {
  duration: 0.22,
  ease: [0.22, 1, 0.36, 1] as const,
};

export const TRANSITION_FAST_FADE = {
  duration: 0.2,
  ease: [0.22, 1, 0.36, 1] as const,
};

export const MODAL_INITIAL = { opacity: 0, scale: 0.93, y: 16 } as const;
export const MODAL_ANIMATE = { opacity: 1, scale: 1, y: 0 } as const;
export const MODAL_EXIT = { opacity: 0, scale: 0.95, y: 10 } as const;

export const INSTANT_TRANSITION = {
  duration: 0,
};
