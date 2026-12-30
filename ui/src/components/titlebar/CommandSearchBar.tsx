import { useMemo, useState, type RefObject } from 'react';
import { createPortal } from 'react-dom';
import {
  Command,
  History,
  Moon,
  PanelRight,
  Radio,
  Search,
  Settings,
  Sparkles,
  Sun,
  X,
} from 'lucide-react';
import { AnimatePresence, motion } from 'motion/react';
import { desktopApi } from '../../api/tauri';
import { t } from '../../lib/i18n';
import { INSTANT_TRANSITION, SPRING_SNAPPY } from '../../lib/motion';
import { useAppStore } from '../../store/useAppStore';

export function CommandSearchBar({
  open,
  pos,
  wrapRef,
  inputRef,
  dropRef,
  onOpen,
  onClose,
}: {
  open: boolean;
  pos: { left: number; top: number; width: number };
  wrapRef: RefObject<HTMLDivElement | null>;
  inputRef: RefObject<HTMLInputElement | null>;
  dropRef: RefObject<HTMLDivElement | null>;
  onOpen: () => void;
  onClose: () => void;
}) {
  const lang = useAppStore((s) => s.lang);
  const theme = useAppStore((s) => s.theme);
  const setTheme = useAppStore((s) => s.setTheme);
  const activeTab = useAppStore((s) => s.activeTab);
  const setActiveTab = useAppStore((s) => s.setActiveTab);
  const setActiveUtilitySheet = useAppStore((s) => s.setActiveUtilitySheet);
  const setSystemTool = useAppStore((s) => s.setSystemTool);
  const setCategoryFilter = useAppStore((s) => s.setCategoryFilter);
  const resetFilters = useAppStore((s) => s.resetFilters);
  const inspectorOpen = useAppStore((s) => s.inspectorOpen);
  const setInspectorOpen = useAppStore((s) => s.setInspectorOpen);
  const setQrPairingOpen = useAppStore((s) => s.setQrPairingOpen);
  const searchQuery = useAppStore((s) => s.searchQuery);
  const setSearchQuery = useAppStore((s) => s.setSearchQuery);
  const rowsCount = useAppStore((s) => s.rows.length);
  const reduced = useAppStore((s) => s.reducedEffects);

  const [cmdHighlight, setCmdHighlight] = useState(0);
  const cmdWrapRef = wrapRef;
  const cmdInputRef = inputRef;
  const cmdDropRef = dropRef;
  const cmdOpen = open;
  const cmdPos = pos;
  const setCmdOpen = (v: boolean) => {
    if (v) onOpen();
    else onClose();
  };

  const quickCommands = useMemo(() => {
    const isDarkNow =
      theme === 'dark' ||
      (theme === 'system' &&
        typeof document !== 'undefined' &&
        document.documentElement.classList.contains('dark'));
    return [
      {
        id: 'lag',
        icon: Sparkles,
        label: t(lang, 'Diagnose Slowness & RAM Hogs', 'Chẩn đoán máy chậm & ứng dụng ngốn RAM'),
        hint: 'Ctrl+2',
        run: () => {
          setSystemTool('lag');
          setActiveTab('system');
          setCmdOpen(false);
        },
      },
      {
        id: 'safe',
        icon: Search,
        label: t(lang, 'Filter Safe to Clean Apps', 'Lọc ứng dụng Nên dọn an toàn'),
        hint: t(lang, 'Safe', 'Nên dọn'),
        run: () => {
          resetFilters();
          setCategoryFilter('safeToClean');
          setActiveTab('apps');
          setCmdOpen(false);
        },
      },
      {
        id: 'adtrap',
        icon: Radio,
        label: t(lang, 'Open Popup Ad Watcher (30s)', 'Mở Bẫy quảng cáo bật lên (30 giây)'),
        hint: 'Ad Guard',
        run: () => {
          setSystemTool('adtrap');
          setActiveTab('system');
          setCmdOpen(false);
        },
      },
      {
        id: 'pane',
        icon: PanelRight,
        label: inspectorOpen
          ? t(lang, 'Hide App Details Panel', 'Ẩn khung chi tiết ứng dụng')
          : t(lang, 'Show App Details Panel', 'Hiện khung chi tiết ứng dụng'),
        hint: 'Ctrl+I',
        run: () => {
          setActiveTab('apps');
          setInspectorOpen(!inspectorOpen);
          setCmdOpen(false);
        },
      },
      {
        id: 'recovery',
        icon: History,
        label: t(lang, 'Open Recovery & Undo', 'Mở Khôi phục & Hoàn tác'),
        hint: 'Ctrl+H',
        run: () => {
          setActiveUtilitySheet('recovery');
          void desktopApi.refreshHistory();
          setCmdOpen(false);
        },
      },
      {
        id: 'theme',
        icon: isDarkNow ? Sun : Moon,
        label: isDarkNow
          ? t(lang, 'Switch to Light Mode', 'Chuyển sang giao diện Sáng')
          : t(lang, 'Switch to Dark Mode', 'Chuyển sang giao diện Tối'),
        hint: t(lang, 'Theme', 'Chủ đề'),
        run: () => {
          setTheme(isDarkNow ? 'light' : 'dark');
          setCmdOpen(false);
        },
      },
      {
        id: 'settings',
        icon: Settings,
        label: t(lang, 'Open Settings & Wireless QR', 'Mở Cài đặt & Ghép đôi Wi-Fi QR'),
        hint: 'Ctrl+3',
        run: () => {
          setActiveTab('settings');
          setCmdOpen(false);
        },
      },
    ];
  }, [
    lang,
    theme,
    setSystemTool,
    setActiveTab,
    resetFilters,
    setCategoryFilter,
    inspectorOpen,
    setInspectorOpen,
    setActiveUtilitySheet,
    setTheme,
    setQrPairingOpen,
  ]);

  return (
      <div
        ref={cmdWrapRef}
        className="apple-input-shell flex-1 max-w-[480px] min-w-[180px] h-[var(--control-h-md)] relative flex items-center rounded-full"
      >
        <Search
          size={13.5}
          className="ml-3 mr-2 text-[var(--text-muted)] shrink-0 pointer-events-none"
        />
        <input
          ref={cmdInputRef}
          type="text"
          data-command-search-input="true"
          aria-label={t(lang, 'Search apps', 'Tìm ứng dụng')}
          placeholder={t(lang, 'Search apps...', 'Tìm ứng dụng hoặc gõ lệnh nhanh...')}
          value={searchQuery}
          onFocus={() => {
            setCmdOpen(true);
            setCmdHighlight(0);
          }}
          onChange={(e) => {
            const val = e.target.value;
            setSearchQuery(val);
            if (activeTab !== 'apps' && val.trim().length > 0) {
              setActiveTab('apps');
            }
          }}
          onKeyDown={(e) => {
            if (!cmdOpen) return;
            if (e.key === 'ArrowDown') {
              e.preventDefault();
              setCmdHighlight((i) => (i + 1) % quickCommands.length);
            } else if (e.key === 'ArrowUp') {
              e.preventDefault();
              setCmdHighlight((i) => (i - 1 + quickCommands.length) % quickCommands.length);
            } else if (e.key === 'Enter') {
              if (searchQuery.trim().length > 0) {
                setCmdOpen(false);
                cmdInputRef.current?.blur();
              } else {
                e.preventDefault();
                quickCommands[cmdHighlight]?.run();
              }
            } else if (e.key === 'Escape') {
              e.preventDefault();
              setCmdOpen(false);
              cmdInputRef.current?.blur();
            }
          }}
          className="flex-1 min-w-0 h-full bg-transparent text-[12.5px] text-[var(--text-primary)] placeholder:text-[var(--text-muted)] focus:outline-none focus-visible:outline-none pr-14"
        />
        {searchQuery ? (
          <button
            type="button"
            aria-label={t(lang, 'Clear search', 'Xóa tìm kiếm')}
            onClick={() => {
              setSearchQuery('');
              cmdInputRef.current?.focus();
            }}
            className="absolute right-2 w-5 h-5 rounded hover:bg-[var(--bg-control)] text-[var(--text-muted)] hover:text-[var(--text-primary)] flex items-center justify-center cursor-pointer"
          >
            <X size={12.5} />
          </button>
        ) : (
          <kbd className="apple-kbd absolute right-2 pointer-events-none">Ctrl K</kbd>
        )}

        {createPortal(
          <AnimatePresence>
            {cmdOpen && (
              <motion.div
                key="omni-command-dropdown"
                ref={cmdDropRef}
                role="listbox"
                aria-label={t(lang, 'Quick Commands', 'Lệnh nhanh')}
                style={{ left: cmdPos.left, top: cmdPos.top, width: cmdPos.width }}
                initial={reduced ? false : { opacity: 0, y: -4, scale: 0.99 }}
                animate={{ opacity: 1, y: 0, scale: 1 }}
                exit={reduced ? undefined : { opacity: 0, y: -4, scale: 0.99 }}
                transition={reduced ? INSTANT_TRANSITION : SPRING_SNAPPY}
                className="apple-glass-popover fixed z-50 rounded-[var(--radius-menu)] border overflow-hidden select-none"
              >
                <div className="px-3 py-1.5 bg-[var(--bg-shell)] border-b border-[var(--hairline)] flex items-center justify-between text-[10.5px] font-semibold uppercase tracking-[0.05em] text-[var(--text-muted)]">
                  <span className="flex items-center gap-1.5">
                    <Command size={11} />
                    {t(lang, 'Quick Commands & Instant Filter', 'Lệnh nhanh & Lọc tức thì')}
                  </span>
                  <button
                    type="button"
                    onClick={() => setCmdOpen(false)}
                    className="hover:text-[var(--text-primary)] cursor-pointer"
                  >
                    Esc
                  </button>
                </div>
                <div className="p-1.5 flex flex-col gap-0.5">
                  {quickCommands.map((cmd, idx) => {
                    const Icon = cmd.icon;
                    const active = idx === cmdHighlight && searchQuery.trim().length === 0;
                    return (
                      <button
                        key={cmd.id}
                        type="button"
                        role="option"
                        aria-selected={active}
                        onMouseEnter={() => setCmdHighlight(idx)}
                        onClick={cmd.run}
                        className={`h-[32px] px-2.5 rounded-[8px] flex items-center justify-between gap-2 text-[12.5px] text-left cursor-pointer transition-colors ${
                          active
                            ? 'bg-[var(--accent-soft)] text-[var(--accent-text)] font-medium'
                            : 'text-[var(--text-primary)] hover:bg-[var(--bg-control)]'
                        }`}
                      >
                        <span className="flex items-center gap-2 min-w-0">
                          <Icon size={13.5} className="shrink-0 opacity-85" />
                          <span className="truncate">{cmd.label}</span>
                        </span>
                        <kbd className="apple-kbd shrink-0">{cmd.hint}</kbd>
                      </button>
                    );
                  })}
                </div>
                {searchQuery.trim().length > 0 && (
                  <div className="px-3 py-2 bg-[var(--bg-shell)]/70 border-t border-[var(--hairline)] flex items-center justify-between text-[11.5px] text-[var(--text-secondary)]">
                    <span>
                      {t(
                        lang,
                        `Filtering ${rowsCount} apps for "${searchQuery.trim()}"`,
                        `Đang lọc ${rowsCount} ứng dụng theo "${searchQuery.trim()}"`,
                      )}
                    </span>
                    <button
                      type="button"
                      onClick={() => {
                        setActiveTab('apps');
                        setCmdOpen(false);
                      }}
                      className="text-[var(--accent-text)] font-medium cursor-pointer"
                    >
                      {t(lang, 'View results ↵', 'Xem danh sách ↵')}
                    </button>
                  </div>
                )}
              </motion.div>
            )}
          </AnimatePresence>,
          document.body,
        )}
      </div>
  );
}
