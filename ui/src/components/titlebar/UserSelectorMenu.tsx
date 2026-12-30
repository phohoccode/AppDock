import type { RefObject } from 'react';
import { createPortal } from 'react-dom';
import { ChevronDown, User } from 'lucide-react';
import { AnimatePresence, motion } from 'motion/react';
import { desktopApi } from '../../api/tauri';
import { t } from '../../lib/i18n';
import { INSTANT_TRANSITION, SPRING_SNAPPY } from '../../lib/motion';
import { useAppStore } from '../../store/useAppStore';

export function UserSelectorMenu({
  open,
  pos,
  btnRef,
  menuRef,
  onToggle,
  onClose,
}: {
  open: boolean;
  pos: { left: number; top: number };
  btnRef: RefObject<HTMLButtonElement | null>;
  menuRef: RefObject<HTMLDivElement | null>;
  onToggle: () => void;
  onClose: () => void;
}) {
  const lang = useAppStore((s) => s.lang);
  const users = useAppStore((s) => s.users);
  const activeUserId = useAppStore((s) => s.activeUserId);
  const setLoadingPackages = useAppStore((s) => s.setLoadingPackages);
  const reduced = useAppStore((s) => s.reducedEffects);

  if (users.length <= 1) return null;

  const activeUser = users.find((u) => u.id === activeUserId);
  const userLabel = activeUser
    ? `${activeUser.name} (${activeUser.id})`
    : t(lang, 'Profile', 'Hồ sơ');

  const userBtnRef = btnRef;
  const userMenuRef = menuRef;
  const userMenuOpen = open;
  const userMenuPos = pos;
  const setUserMenuOpen = (v: boolean | ((prev: boolean) => boolean)) => {
    if (typeof v === 'function') onToggle();
    else if (!v) onClose();
    else onToggle();
  };
  const setDevMenuOpen = (_v: boolean) => {};
  const setCmdOpen = (_v: boolean) => {};

  return (
          <div className="relative">
            <button
              ref={userBtnRef}
              type="button"
              aria-haspopup="menu"
              aria-expanded={userMenuOpen}
              onClick={() => {
                setUserMenuOpen((v) => !v);
                setDevMenuOpen(false);
                setCmdOpen(false);
              }}
              className="inline-flex items-center gap-1.5 h-[var(--control-h-md)] px-3 rounded-full bg-[var(--bg-canvas)] border border-[var(--border)] hover:border-[var(--border-strong)] text-[12.5px] font-medium text-[var(--text-primary)] max-w-[164px] cursor-pointer transition-colors"
            >
              <User size={13} strokeWidth={1.85} className="text-[var(--text-muted)] shrink-0" />
              <span className="truncate leading-[1.3]">{userLabel}</span>
              <ChevronDown size={12} className="text-[var(--text-muted)] shrink-0" />
            </button>

            {createPortal(
              <AnimatePresence>
                {userMenuOpen && (
                  <motion.div
                    key="user-dropdown"
                    ref={userMenuRef}
                    role="menu"
                    style={{ left: userMenuPos.left, top: userMenuPos.top }}
                    initial={reduced ? false : { opacity: 0, y: -4, scale: 0.98 }}
                    animate={{ opacity: 1, y: 0, scale: 1 }}
                    exit={reduced ? undefined : { opacity: 0, y: -4, scale: 0.98 }}
                    transition={reduced ? INSTANT_TRANSITION : SPRING_SNAPPY}
                    className="apple-glass-popover fixed w-[212px] rounded-[var(--radius-menu)] border p-1.5 z-50 select-none"
                  >
                    {users.map((u) => {
                      const isCur = activeUserId === u.id;
                      return (
                        <button
                          key={u.id}
                          type="button"
                          role="menuitem"
                          disabled={!u.accessible}
                          onClick={() => {
                            setUserMenuOpen(false);
                            if (!isCur) {
                              setLoadingPackages(true);
                              void desktopApi.selectUser(u.id);
                            }
                          }}
                          className={`w-full flex items-center justify-between h-[var(--control-h-md)] px-3 rounded-[8px] border text-left text-[13px] cursor-pointer disabled:opacity-45 disabled:cursor-not-allowed transition-colors ${
                            isCur
                              ? 'bg-[var(--accent-soft)] border-[var(--accent-border)] text-[var(--accent-text)] font-semibold'
                              : 'border-transparent text-[var(--text-primary)] hover:bg-[var(--bg-control)]'
                          }`}
                        >
                          <span className="truncate leading-[1.35]">
                            {u.name} ({u.id})
                          </span>
                          {!u.accessible && (
                            <span className="text-[11.5px] text-[var(--text-muted)] shrink-0">
                              {t(lang, 'Locked', 'Khóa')}
                            </span>
                          )}
                        </button>
                      );
                    })}
                  </motion.div>
                )}
              </AnimatePresence>,
              document.body,
            )}
          </div>
  );
}
