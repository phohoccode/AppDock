import { useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import { createPortal } from 'react-dom';
import {
  ChevronDown,
  Command,
  Copy,
  History,
  Minus,
  Moon,
  PanelRight,
  Plus,
  QrCode,
  Radio,
  RefreshCw,
  Search,
  Settings,
  Smartphone,
  Sparkles,
  Square,
  Sun,
  Usb,
  User,
  Wifi,
  X,
} from 'lucide-react';
import { AnimatePresence, motion } from 'motion/react';
import { desktopApi } from '../api/tauri';
import { t } from '../lib/i18n';
import { INSTANT_TRANSITION, SPRING_SNAPPY } from '../lib/motion';
import { useAppStore } from '../store/useAppStore';
import { AppleButton, AppleIconButton, PillBadge } from './AppleControls';

export function TitleBar() {
  const lang = useAppStore((s) => s.lang);
  const theme = useAppStore((s) => s.theme);
  const setTheme = useAppStore((s) => s.setTheme);
  const devices = useAppStore((s) => s.devices);
  const activeDevice = useAppStore((s) => s.activeDevice);
  const users = useAppStore((s) => s.users);
  const activeUserId = useAppStore((s) => s.activeUserId);
  const activeTab = useAppStore((s) => s.activeTab);
  const activeUtilitySheet = useAppStore((s) => s.activeUtilitySheet);
  const setActiveTab = useAppStore((s) => s.setActiveTab);
  const setActiveUtilitySheet = useAppStore((s) => s.setActiveUtilitySheet);
  const setSystemTool = useAppStore((s) => s.setSystemTool);
  const setCategoryFilter = useAppStore((s) => s.setCategoryFilter);
  const resetFilters = useAppStore((s) => s.resetFilters);
  const inspectorOpen = useAppStore((s) => s.inspectorOpen);
  const setInspectorOpen = useAppStore((s) => s.setInspectorOpen);
  const setQrPairingOpen = useAppStore((s) => s.setQrPairingOpen);
  const safetyMode = useAppStore((s) => s.safetyMode);
  const searchQuery = useAppStore((s) => s.searchQuery);
  const setSearchQuery = useAppStore((s) => s.setSearchQuery);
  const rowsCount = useAppStore((s) => s.rows.length);
  const loadingPackages = useAppStore((s) => s.loadingPackages);
  const setLoadingPackages = useAppStore((s) => s.setLoadingPackages);
  const batchRunning = useAppStore((s) => s.batchProgress.running);
  const apkInstallRunning = useAppStore((s) => s.apkInstall.running);
  const reduced = useAppStore((s) => s.reducedEffects);
  const windowMaximized = useAppStore((s) => s.windowMaximized);
  const setWindowMaximized = useAppStore((s) => s.setWindowMaximized);
  const pushToast = useAppStore((s) => s.pushToast);

  const [devMenuOpen, setDevMenuOpen] = useState(false);
  const [userMenuOpen, setUserMenuOpen] = useState(false);
  const [cmdOpen, setCmdOpen] = useState(false);
  const [cmdHighlight, setCmdHighlight] = useState(0);
  const [devMenuPos, setDevMenuPos] = useState<{ left: number; top: number }>({ left: 14, top: 50 });
  const [userMenuPos, setUserMenuPos] = useState<{ left: number; top: number }>({ left: 220, top: 50 });
  const [cmdPos, setCmdPos] = useState<{ left: number; top: number; width: number }>({
    left: 320,
    top: 50,
    width: 440,
  });

  const devBtnRef = useRef<HTMLButtonElement>(null);
  const userBtnRef = useRef<HTMLButtonElement>(null);
  const devMenuRef = useRef<HTMLDivElement>(null);
  const userMenuRef = useRef<HTMLDivElement>(null);
  const cmdWrapRef = useRef<HTMLDivElement>(null);
  const cmdInputRef = useRef<HTMLInputElement>(null);
  const cmdDropRef = useRef<HTMLDivElement>(null);

  useLayoutEffect(() => {
    if (devMenuOpen && devBtnRef.current) {
      const r = devBtnRef.current.getBoundingClientRect();
      setDevMenuPos({
        left: Math.max(8, Math.min(r.left, window.innerWidth - 284)),
        top: r.bottom + 6,
      });
    }
  }, [devMenuOpen]);

  useLayoutEffect(() => {
    if (userMenuOpen && userBtnRef.current) {
      const r = userBtnRef.current.getBoundingClientRect();
      setUserMenuPos({
        left: Math.max(8, Math.min(r.left, window.innerWidth - 224)),
        top: r.bottom + 6,
      });
    }
  }, [userMenuOpen]);

  useLayoutEffect(() => {
    if (cmdOpen && cmdWrapRef.current) {
      const r = cmdWrapRef.current.getBoundingClientRect();
      setCmdPos({
        left: Math.max(8, Math.min(r.left, window.innerWidth - r.width - 8)),
        top: r.bottom + 6,
        width: Math.max(320, Math.min(r.width, window.innerWidth - 16)),
      });
    }
  }, [cmdOpen]);

  // Listen for Ctrl+K / Ctrl+F focus-search event from App.tsx
  useEffect(() => {
    const onFocusSearch = () => {
      cmdInputRef.current?.focus();
      cmdInputRef.current?.select();
      setCmdOpen(true);
      setCmdHighlight(0);
    };
    window.addEventListener('appdock:focus-search', onFocusSearch);
    return () => window.removeEventListener('appdock:focus-search', onFocusSearch);
  }, []);

  useEffect(() => {
    const onDown = (e: MouseEvent) => {
      const target = e.target as Node;
      if (
        devBtnRef.current &&
        !devBtnRef.current.contains(target) &&
        (!devMenuRef.current || !devMenuRef.current.contains(target))
      ) {
        setDevMenuOpen(false);
      }
      if (
        userBtnRef.current &&
        !userBtnRef.current.contains(target) &&
        (!userMenuRef.current || !userMenuRef.current.contains(target))
      ) {
        setUserMenuOpen(false);
      }
      if (
        cmdWrapRef.current &&
        !cmdWrapRef.current.contains(target) &&
        (!cmdDropRef.current || !cmdDropRef.current.contains(target))
      ) {
        setCmdOpen(false);
      }
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        setDevMenuOpen(false);
        setUserMenuOpen(false);
        setCmdOpen(false);
      }
    };
    const onResize = () => {
      setDevMenuOpen(false);
      setUserMenuOpen(false);
      setCmdOpen(false);
    };
    window.addEventListener('mousedown', onDown);
    window.addEventListener('keydown', onKey);
    window.addEventListener('resize', onResize);
    return () => {
      window.removeEventListener('mousedown', onDown);
      window.removeEventListener('keydown', onKey);
      window.removeEventListener('resize', onResize);
    };
  }, []);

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
  ]);

  const connLabel = activeDevice
    ? activeDevice.connection === 'usb'
      ? 'USB'
      : 'Wi-Fi'
    : '';
  const deviceLabel = activeDevice
    ? `${activeDevice.displayName} · ${connLabel}`
    : t(lang, 'No Device Connected', 'Chưa kết nối thiết bị');

  const activeUser = users.find((u) => u.id === activeUserId);
  const userLabel = activeUser
    ? `${activeUser.name} (${activeUser.id})`
    : t(lang, 'Profile', 'Hồ sơ');

  const handleRefresh = async () => {
    if (activeDevice) setLoadingPackages(true);
    try {
      await desktopApi.refreshDevices();
      if (activeUtilitySheet === 'recovery') {
        await desktopApi.refreshHistory();
      }
    } catch (e) {
      setLoadingPackages(false);
      pushToast({ level: 'error', en: String(e), vi: String(e) });
    }
  };

  const handleInstallApk = async () => {
    try {
      const files = await desktopApi.pickApkFiles();
      if (files && files.length > 0) {
        await desktopApi.installApks({
          paths: files,
          allowDowngrade: false,
          grantRuntimePermissions: false,
        });
      }
    } catch (e) {
      pushToast({ level: 'error', en: String(e), vi: String(e) });
    }
  };

  const handleToggleMaximize = async () => {
    await desktopApi.window.toggleMaximize();
    const maxed = await desktopApi.window.isMaximized();
    setWindowMaximized(maxed);
  };

  const canInstall =
    Boolean(activeDevice) && !apkInstallRunning && !batchRunning && !loadingPackages;

  return (
    <header
      data-tauri-drag-region
      onDoubleClick={(e) => {
        if ((e.target as HTMLElement).closest('button, input, [role="menu"], [role="listbox"]')) return;
        void handleToggleMaximize();
      }}
      className="h-[var(--titlebar-h)] shrink-0 bg-[var(--bg-shell)] border-b border-[var(--border)] px-3 flex items-center justify-between gap-3 select-none relative z-30"
    >
      {/* Left: Brand Emblem + Device Dropdown + Profile + Refresh */}
      <div className="titlebar-chrome flex items-center gap-2 min-w-0 shrink-0 transition-opacity duration-150">
        <div
          aria-hidden="true"
          className="w-[26px] h-[26px] rounded-[6px] bg-[var(--accent)] inline-flex items-center justify-center shrink-0 shadow-[inset_0_1px_0_rgba(255,255,255,0.2)]"
        >
          <svg width="14" height="14" viewBox="0 0 24 24" fill="none">
            <rect x="3" y="3" width="7.5" height="7.5" rx="2" fill="white" />
            <path
              d="M17.25 3L21 4.4V8.2C21 10.6 19.35 12.2 17.25 13C15.15 12.2 13.5 10.6 13.5 8.2V4.4L17.25 3Z"
              fill="white"
            />
            <path
              d="M15.7 7.9L16.85 9.05L19.05 6.85"
              stroke="var(--accent)"
              strokeWidth="1.8"
              strokeLinecap="round"
              strokeLinejoin="round"
            />
            <rect x="3" y="12.5" width="7.5" height="7.5" rx="2" fill="white" />
            <rect x="13.5" y="12.5" width="7.5" height="7.5" rx="2" fill="white" />
            <rect x="3.5" y="21.2" width="17" height="2" rx="1" fill="white" />
          </svg>
        </div>

        {/* Device Dropdown */}
        <div className="relative">
          <button
            ref={devBtnRef}
            type="button"
            aria-haspopup="menu"
            aria-expanded={devMenuOpen}
            onClick={() => {
              setDevMenuOpen((v) => !v);
              setUserMenuOpen(false);
              setCmdOpen(false);
            }}
            className="inline-flex items-center gap-2 h-[var(--control-h-md)] px-3 rounded-full bg-[var(--bg-canvas)] border border-[var(--border)] shadow-[var(--shadow-control)] hover:border-[var(--border-strong)] text-[12.5px] font-medium text-[var(--text-primary)] max-w-[248px] cursor-pointer transition-colors duration-100"
          >
            <span
              aria-hidden="true"
              className={`w-[6.5px] h-[6.5px] rounded-full shrink-0 ${
                activeDevice ? 'bg-[var(--success)]' : 'bg-[var(--text-tertiary)]'
              }`}
            />
            {activeDevice ? (
              activeDevice.connection === 'usb' ? (
                <Usb size={13} strokeWidth={1.85} className="text-[var(--text-muted)] shrink-0" />
              ) : (
                <Wifi size={13} strokeWidth={1.85} className="text-[var(--accent-text)] shrink-0" />
              )
            ) : (
              <Smartphone size={13} strokeWidth={1.85} className="text-[var(--text-muted)] shrink-0" />
            )}
            <span className="truncate leading-[1.3]">{deviceLabel}</span>
            <ChevronDown size={12} className="text-[var(--text-muted)] shrink-0" />
          </button>

          {createPortal(
            <AnimatePresence>
              {devMenuOpen && (
                <motion.div
                  key="device-dropdown"
                  ref={devMenuRef}
                  role="menu"
                  style={{ left: devMenuPos.left, top: devMenuPos.top }}
                  initial={reduced ? false : { opacity: 0, y: -4, scale: 0.98 }}
                  animate={{ opacity: 1, y: 0, scale: 1 }}
                  exit={reduced ? undefined : { opacity: 0, y: -4, scale: 0.98 }}
                  transition={reduced ? INSTANT_TRANSITION : SPRING_SNAPPY}
                  className="apple-glass-popover fixed w-[272px] rounded-[var(--radius-menu)] border p-1.5 z-50 select-none"
                >
                  {devices.map((dev) => {
                    const isCur = activeDevice?.physicalSerial === dev.physicalSerial;
                    return (
                      <button
                        key={dev.physicalSerial}
                        type="button"
                        role="menuitem"
                        onClick={() => {
                          setDevMenuOpen(false);
                          if (!isCur) {
                            setLoadingPackages(true);
                            void desktopApi.selectDevice(dev.physicalSerial);
                          }
                        }}
                        className={`w-full flex items-center justify-between gap-2 h-[var(--control-h-md)] px-2.5 rounded-[8px] border text-left text-[13px] cursor-pointer transition-colors ${
                          isCur
                            ? 'bg-[var(--accent-soft)] border-[var(--accent-border)] text-[var(--accent-text)] font-medium'
                            : 'border-transparent text-[var(--text-primary)] hover:bg-[var(--bg-control)]'
                        }`}
                      >
                        <span className="truncate leading-[1.35]">
                          {dev.displayName} · Android {dev.androidRelease}
                        </span>
                        <span className="text-[11.5px] font-semibold text-[var(--text-muted)] shrink-0">
                          {dev.connection === 'usb' ? 'USB' : 'Wi-Fi'}
                        </span>
                      </button>
                    );
                  })}
                  {devices.length > 0 && <div className="my-1 border-t border-[var(--border)]" />}
                  <button
                    type="button"
                    role="menuitem"
                    onClick={() => {
                      setDevMenuOpen(false);
                      setQrPairingOpen(true);
                    }}
                    className="w-full flex items-center gap-2 h-[var(--control-h-md)] px-2.5 rounded-[8px] text-left text-[13px] text-[var(--text-primary)] hover:bg-[var(--bg-control)] cursor-pointer transition-colors"
                  >
                    <QrCode size={14} className="text-[var(--accent-text)] shrink-0" />
                    <span className="truncate leading-[1.35]">
                      {t(lang, 'Pair over Wi-Fi (QR Code)...', 'Ghép đôi Wi-Fi (Mã QR)...')}
                    </span>
                  </button>
                  <button
                    type="button"
                    role="menuitem"
                    onClick={() => {
                      setDevMenuOpen(false);
                      useAppStore.getState().setSettingsSection('wireless');
                      setActiveTab('settings');
                    }}
                    className="w-full flex items-center gap-2 h-[var(--control-h-md)] px-2.5 rounded-[8px] text-left text-[13px] text-[var(--text-primary)] hover:bg-[var(--bg-control)] cursor-pointer transition-colors"
                  >
                    <Wifi size={14} className="text-[var(--text-muted)] shrink-0" />
                    <span className="truncate leading-[1.35]">
                      {t(lang, 'Connect over Wi-Fi...', 'Kết nối qua Wi-Fi...')}
                    </span>
                  </button>
                </motion.div>
              )}
            </AnimatePresence>,
            document.body,
          )}
        </div>

        {/* Multi-user Selector */}
        {users.length > 1 && (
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
        )}

        <AppleIconButton
          disabled={loadingPackages || batchRunning}
          aria-label={t(lang, 'Refresh', 'Làm mới')}
          aria-keyshortcuts="Control+R"
          title={t(
            lang,
            'Rescan connected devices and app list (Ctrl+R)',
            'Quét lại thiết bị và danh sách ứng dụng (Ctrl+R)',
          )}
          onClick={() => void handleRefresh()}
        >
          <RefreshCw
            size={14}
            strokeWidth={1.9}
            className={loadingPackages ? 'animate-spin text-[var(--accent)]' : undefined}
          />
        </AppleIconButton>
      </div>

      {/* Center: Google-Inspired Pill Omni-Command & Search Bar */}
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

      {/* Right: Expert Pill + Primary Install APK + Native Window Controls */}
      <div className="titlebar-chrome flex items-center gap-1.5 shrink-0 transition-opacity duration-150">
        {safetyMode === 'expert' && (
          <PillBadge
            label={t(lang, 'Expert Mode', 'Chuyên gia')}
            tone="warning"
            className="h-[24px] px-2"
          />
        )}

        <AppleButton
          variant="primary"
          disabled={!canInstall}
          icon={<Plus size={14} strokeWidth={2.2} />}
          title={t(
            lang,
            'Install .apk or split .apks / .xapk packages onto the active device',
            'Cài đặt tệp .apk hoặc gói .apks / .xapk lên thiết bị đang chọn',
          )}
          onClick={() => void handleInstallApk()}
        >
          {t(lang, 'Install APK', 'Cài APK')}
        </AppleButton>

        {/* Native Windows right-aligned monochrome window controls (crisp 6px Windows 11 corners) */}
        <div className="flex items-center ml-1 pl-1.5 border-l border-[var(--border)] gap-0.5">
          <AppleIconButton
            aria-label={t(lang, 'Minimize', 'Thu nhỏ')}
            onClick={() => void desktopApi.window.minimize()}
            className="!rounded-[6px]"
          >
            <Minus size={14} strokeWidth={1.75} />
          </AppleIconButton>
          <AppleIconButton
            aria-label={
              windowMaximized
                ? t(lang, 'Restore Down', 'Thu gọn cửa sổ')
                : t(lang, 'Maximize', 'Phóng to')
            }
            onClick={() => void handleToggleMaximize()}
            className="!rounded-[6px]"
          >
            {windowMaximized ? (
              <Copy size={12} strokeWidth={1.75} />
            ) : (
              <Square size={12} strokeWidth={1.75} />
            )}
          </AppleIconButton>
          <AppleIconButton
            danger
            aria-label={t(lang, 'Close', 'Đóng')}
            onClick={() => void desktopApi.window.close()}
            className="!rounded-[6px]"
          >
            <X size={15} strokeWidth={1.75} />
          </AppleIconButton>
        </div>
      </div>
    </header>
  );
}
