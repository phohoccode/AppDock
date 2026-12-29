import {
  Cpu,
  Layers,
  LayoutGrid,
  PanelLeftClose,
  PanelLeftOpen,
  RotateCcw,
  Settings,
  ShieldAlert,
  ShieldCheck,
  Smartphone,
} from 'lucide-react';
import { motion } from 'motion/react';
import { desktopApi } from '../api/tauri';
import { t } from '../lib/i18n';
import { INSTANT_TRANSITION, SPRING_SNAPPY } from '../lib/motion';
import { useAppStore } from '../store/useAppStore';
import type { NavTab } from '../types/ipc';
import { AppleIconButton } from './AppleControls';

export function Sidebar() {
  const lang = useAppStore((s) => s.lang);
  const activeTab = useAppStore((s) => s.activeTab);
  const setActiveTab = useAppStore((s) => s.setActiveTab);
  const activeDevice = useAppStore((s) => s.activeDevice);
  const totalApps = useAppStore((s) => s.counts.total);
  const dynamic = useAppStore((s) => s.dynamicProtections);
  const reduced = useAppStore((s) => s.reducedEffects);
  const collapsed = useAppStore((s) => s.sidebarCollapsed);
  const setCollapsed = useAppStore((s) => s.setSidebarCollapsed);

  const items: Array<{ id: NavTab; icon: typeof LayoutGrid; label: string; shortcut: string }> = [
    { id: 'apps', icon: LayoutGrid, label: t(lang, 'Apps', 'Ứng dụng'), shortcut: 'Ctrl+1' },
    { id: 'system', icon: Cpu, label: t(lang, 'System', 'Hệ thống'), shortcut: 'Ctrl+5' },
    { id: 'recovery', icon: RotateCcw, label: t(lang, 'Recovery', 'Khôi phục'), shortcut: 'Ctrl+2' },
    { id: 'profiles', icon: Layers, label: t(lang, 'Profiles', 'Cấu hình'), shortcut: 'Ctrl+3' },
    { id: 'settings', icon: Settings, label: t(lang, 'Settings', 'Cài đặt'), shortcut: 'Ctrl+4' },
  ];

  const handleNav = (id: NavTab) => {
    setActiveTab(id);
    if (id === 'recovery') {
      void desktopApi.refreshHistory();
    }
  };

  const deviceStatusTitle = activeDevice
    ? `${totalApps} ${t(lang, 'apps ready', 'ứng dụng')}`
    : t(lang, 'Waiting for device', 'Chờ thiết bị');

  const safetyTitle = dynamic?.allMandatoryVerified
    ? t(
        lang,
        'Protection Active — Home screen, keyboard, and essential system apps are locked.',
        'Đang bảo vệ — Màn hình chính, bàn phím và các ứng dụng quan trọng luôn được khóa.',
      )
    : t(
        lang,
        'Strict protection is active until device checks complete.',
        'Đang bật bảo vệ nghiêm ngặt cho tới khi kiểm tra máy xong.',
      );

  return (
    <aside
      data-collapsed={collapsed ? 'true' : 'false'}
      aria-label={t(lang, 'Sidebar', 'Thanh điều hướng')}
      className={`${
        collapsed ? 'w-[58px] px-2' : 'w-[192px] px-3'
      } shrink-0 h-full flex flex-col justify-between py-3.5 bg-[var(--bg-sidebar)] border-r border-[var(--border)] select-none transition-[width] duration-150 ease-out`}
    >
      <div>
        {/* Brand + Collapse Toggle */}
        <div
          className={`mb-4 flex items-center ${
            collapsed ? 'flex-col gap-2 justify-center' : 'justify-between px-1.5'
          }`}
        >
          <div className="flex items-center gap-2.5 min-w-0">
            <div className="w-6 h-6 rounded-[6px] bg-gradient-to-b from-[#1e90ff] to-[#0066d6] inline-flex items-center justify-center shadow-[0_1px_3px_rgba(0,113,227,0.35),inset_0_1px_0_rgba(255,255,255,0.35)] shrink-0">
              <LayoutGrid size={13} strokeWidth={2.2} className="text-white" />
            </div>
            {!collapsed && (
              <span className="type-title-2 text-[var(--text-primary)] truncate">AppDock</span>
            )}
          </div>

          <AppleIconButton
            size="sm"
            aria-label={
              collapsed
                ? t(lang, 'Expand sidebar', 'Mở rộng thanh bên')
                : t(lang, 'Collapse sidebar', 'Thu gọn thanh bên')
            }
            aria-expanded={!collapsed}
            aria-keyshortcuts="Control+\\"
            title={
              collapsed
                ? t(lang, 'Expand sidebar (Ctrl+\\)', 'Mở rộng thanh bên (Ctrl+\\)')
                : t(lang, 'Collapse sidebar (Ctrl+\\)', 'Thu gọn thanh bên (Ctrl+\\)')
            }
            onClick={() => setCollapsed(!collapsed)}
          >
            {collapsed ? <PanelLeftOpen size={14} /> : <PanelLeftClose size={14} />}
          </AppleIconButton>
        </div>

        <nav aria-label="Main navigation" className="flex flex-col gap-1">
          {items.map((item) => {
            const Icon = item.icon;
            const selected = activeTab === item.id;
            return (
              <button
                key={item.id}
                type="button"
                aria-current={selected ? 'page' : undefined}
                aria-label={item.label}
                aria-keyshortcuts={item.shortcut.replace('Ctrl', 'Control')}
                title={`${item.label} (${item.shortcut})`}
                onClick={() => handleNav(item.id)}
                className={`relative h-[36px] w-full ${
                  collapsed ? 'px-0 justify-center' : 'px-2.5 gap-2.5'
                } rounded-[var(--radius-inner)] flex items-center text-[13.5px] font-semibold cursor-pointer transition-colors ${
                  selected
                    ? 'text-[var(--accent)]'
                    : 'text-[var(--text-primary)] hover:bg-[var(--bg-control)]/70'
                }`}
              >
                {selected && (
                  <motion.span
                    layoutId={reduced ? undefined : 'sidebar-active-pill'}
                    transition={reduced ? INSTANT_TRANSITION : SPRING_SNAPPY}
                    className="absolute inset-0 rounded-[var(--radius-inner)] bg-[var(--accent-soft)] shadow-[inset_0_0_0_0.5px_color-mix(in_srgb,var(--accent)_22%,transparent)]"
                  />
                )}
                <Icon
                  size={16}
                  strokeWidth={1.9}
                  className={`relative z-10 shrink-0 ${
                    selected ? 'text-[var(--accent)]' : 'text-[var(--text-muted)]'
                  }`}
                />
                {!collapsed && (
                  <span className="relative z-10 leading-[1.35] truncate">{item.label}</span>
                )}
              </button>
            );
          })}
        </nav>
      </div>

      {/* Calm Footer Status */}
      <div
        className={`pt-3 border-t border-[var(--border)] flex flex-col gap-2 ${
          collapsed ? 'items-center px-0' : 'px-2'
        }`}
      >
        <div
          title={deviceStatusTitle}
          className="flex items-center gap-2 type-footnote font-semibold text-[var(--text-muted)] tabular-nums"
        >
          <Smartphone
            size={15}
            strokeWidth={1.9}
            className={
              activeDevice ? 'text-[var(--accent)] shrink-0' : 'text-[var(--text-muted)] shrink-0'
            }
          />
          {!collapsed && <span className="truncate leading-[1.35]">{deviceStatusTitle}</span>}
        </div>

        <div
          className="flex items-center gap-2 type-footnote font-semibold"
          title={safetyTitle}
        >
          {dynamic?.allMandatoryVerified ? (
            <>
              <ShieldCheck size={15} strokeWidth={2} className="text-[var(--success)] shrink-0" />
              {!collapsed && (
                <span className="text-[var(--success)] leading-[1.35] truncate">
                  {t(lang, 'Protection Active', 'Đang bảo vệ')}
                </span>
              )}
            </>
          ) : (
            <>
              <ShieldAlert size={15} strokeWidth={2} className="text-[var(--warning)] shrink-0" />
              {!collapsed && (
                <span className="text-[var(--warning)] leading-[1.35] truncate">
                  {t(lang, 'Strict Safety', 'Bảo vệ nghiêm ngặt')}
                </span>
              )}
            </>
          )}
        </div>
      </div>
    </aside>
  );
}
