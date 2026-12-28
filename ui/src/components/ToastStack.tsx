import { useEffect } from 'react';
import { AlertCircle, CheckCircle2, Info, X } from 'lucide-react';
import { AnimatePresence, motion } from 'motion/react';
import { INSTANT_TRANSITION, SPRING_SNAPPY } from '../lib/motion';
import { useAppStore } from '../store/useAppStore';

export function ToastStack() {
  const toasts = useAppStore((s) => s.toasts);
  const dismissToast = useAppStore((s) => s.dismissToast);
  const lang = useAppStore((s) => s.lang);
  const reduced = useAppStore((s) => s.reducedEffects);

  useEffect(() => {
    if (toasts.length === 0) return;
    const timers = toasts.map((toast) =>
      window.setTimeout(() => dismissToast(toast.id), toast.level === 'error' ? 7000 : 4500),
    );
    return () => timers.forEach((id) => window.clearTimeout(id));
  }, [toasts, dismissToast]);

  return (
    <div
      aria-live="polite"
      className="fixed bottom-4 right-4 z-50 flex flex-col gap-2 max-w-[400px] pointer-events-none"
    >
      <AnimatePresence>
        {toasts.map((toast) => {
          const msg = lang === 'vi' ? toast.vi : toast.en;
          const Icon =
            toast.level === 'success'
              ? CheckCircle2
              : toast.level === 'error'
                ? AlertCircle
                : Info;
          const iconCol =
            toast.level === 'success'
              ? 'text-[var(--success)]'
              : toast.level === 'error'
                ? 'text-[var(--danger)]'
                : 'text-[var(--accent)]';

          return (
            <motion.div
              key={toast.id}
              initial={reduced ? false : { opacity: 0, y: 12, scale: 0.96 }}
              animate={{ opacity: 1, y: 0, scale: 1 }}
              exit={reduced ? undefined : { opacity: 0, y: 8, scale: 0.96 }}
              transition={reduced ? INSTANT_TRANSITION : SPRING_SNAPPY}
              className="apple-glass pointer-events-auto flex items-start gap-2.5 px-3.5 py-2.5 rounded-[var(--radius-menu)] border text-[13px]"
            >
              <Icon size={16} strokeWidth={2} className={`${iconCol} shrink-0 mt-0.5`} />
              <span className="text-[var(--text-primary)] leading-snug flex-1">{msg}</span>
              <button
                type="button"
                aria-label="Dismiss"
                onClick={() => dismissToast(toast.id)}
                className="text-[var(--text-muted)] hover:text-[var(--text-primary)] cursor-pointer p-0.5 rounded-[6px] hover:bg-[var(--bg-control)] transition-colors"
              >
                <X size={14} />
              </button>
            </motion.div>
          );
        })}
      </AnimatePresence>
    </div>
  );
}
