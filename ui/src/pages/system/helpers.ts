import { formatBytes, t } from '../../lib/i18n';
import type { Language } from '../../types/ipc';

export function formatKb(kb: number | null | undefined): string {
  if (kb == null || kb < 0) return '-';
  return formatBytes(kb * 1024);
}

export function pct(used: number | null, total: number | null): number {
  if (used == null || total == null || total <= 0) return 0;
  return Math.max(0, Math.min(100, Math.round((used / total) * 100)));
}

export function formatSocDisplay(
  manufacturer: string | null | undefined,
  model: string | null | undefined,
  hardware: string | null | undefined,
  cpuCores: number | null | undefined,
  lang: Language,
): string {
  const mfgNorm = (() => {
    const raw = manufacturer?.trim();
    if (!raw) return '';
    const u = raw.toUpperCase();
    if (u === 'QTI' || u === 'QUALCOMM') return 'Qualcomm';
    if (u === 'MTK' || u === 'MEDIATEK') return 'MediaTek';
    if (u === 'SAMSUNG' || u === 'SLSI') return 'Samsung';
    if (u === 'GOOGLE') return 'Google';
    if (u === 'HISI' || u === 'HISILICON') return 'HiSilicon';
    if (u === 'UNISOC' || u === 'SPRD') return 'UNISOC';
    return raw;
  })();

  const mod = model?.trim() || '';
  let base = '';
  if (mfgNorm && mod) {
    base = mod.toLowerCase().startsWith(mfgNorm.toLowerCase()) ? mod : `${mfgNorm} ${mod}`;
  } else {
    base = mod || mfgNorm || hardware?.trim() || '-';
  }

  if (cpuCores != null && cpuCores > 0 && base !== '-') {
    return `${base} (${cpuCores} ${t(lang, 'cores', 'nhân')})`;
  }
  return base;
}

export function formatDisplaySummary(
  size: string | null | undefined,
  dpi: number | null | undefined,
  hz: number | null | undefined,
  maxHz: number | null | undefined,
): string {
  const parts: string[] = [];
  if (size?.trim()) parts.push(size.trim());
  if (dpi != null && dpi > 0) parts.push(`${dpi} dpi`);
  const curR = hz != null && hz > 0 ? Math.round(hz) : null;
  const maxR = maxHz != null && maxHz > 0 ? Math.round(maxHz) : null;
  if (curR != null && maxR != null && maxR > curR + 1) {
    parts.push(`${curR}/${maxR} Hz`);
  } else if (curR != null) {
    parts.push(`${curR} Hz`);
  } else if (maxR != null) {
    parts.push(`${maxR} Hz`);
  }
  return parts.length > 0 ? parts.join(' · ') : '-';
}

export function formatPlugType(plug: string | null | undefined, lang: Language): string | null {
  if (!plug) return null;
  switch (plug.toLowerCase()) {
    case 'ac':
      return t(lang, 'AC', 'Sạc AC');
    case 'usb':
      return 'USB';
    case 'wireless':
      return t(lang, 'Wireless', 'Không dây');
    case 'dock':
      return 'Dock';
    default:
      return plug;
  }
}

export function formatUptime(secs: number | null | undefined, lang: Language): string {
  if (secs == null || secs < 0) return '—';
  const days = Math.floor(secs / 86_400);
  const hours = Math.floor((secs % 86_400) / 3_600);
  const mins = Math.floor((secs % 3_600) / 60);
  if (days > 0) {
    return lang === 'vi'
      ? `${days} ngày ${hours} giờ ${mins} phút`
      : `${days}d ${hours}h ${mins}m`;
  }
  if (hours > 0) {
    return lang === 'vi' ? `${hours} giờ ${mins} phút` : `${hours}h ${mins}m`;
  }
  return lang === 'vi' ? `${Math.max(1, mins)} phút` : `${Math.max(1, mins)}m`;
}

export function formatShortKernel(kernel: string | null | undefined): string {
  if (!kernel?.trim()) return '—';
  const trimmed = kernel.trim();
  const dash = trimmed.indexOf('-');
  return dash > 0 ? trimmed.slice(0, dash) : trimmed;
}

export function formatFirstUseDate(iso: string | null | undefined, lang: Language): string {
  if (!iso?.trim()) return '—';
  const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(iso.trim());
  if (!m) return iso.trim();
  return lang === 'vi' ? `${m[3]}/${m[2]}/${m[1]}` : `${m[1]}-${m[2]}-${m[3]}`;
}

export function formatVerifiedBoot(
  state: string | null | undefined,
  lang: Language,
): { label: string; tone: 'success' | 'warning' | 'danger' | 'neutral' } {
  switch (state?.toLowerCase()) {
    case 'green':
      return {
        label: t(lang, 'Verified (Locked)', 'Nguyên bản (Đã khóa)'),
        tone: 'success',
      };
    case 'yellow':
      return {
        label: t(lang, 'Custom Key', 'Khóa tùy chỉnh'),
        tone: 'warning',
      };
    case 'orange':
      return {
        label: t(lang, 'Unlocked Bootloader', 'Đã mở khóa Bootloader'),
        tone: 'warning',
      };
    case 'red':
      return {
        label: t(lang, 'Verification Failed', 'Lỗi xác thực hệ thống'),
        tone: 'danger',
      };
    default:
      return { label: state?.trim() || '—', tone: 'neutral' };
  }
}

export function formatCryptoState(
  state: string | null | undefined,
  lang: Language,
): { label: string; tone: 'success' | 'warning' | 'neutral' } {
  switch (state?.toLowerCase()) {
    case 'encrypted':
      return { label: t(lang, 'Encrypted', 'Đã mã hóa'), tone: 'success' };
    case 'unencrypted':
      return { label: t(lang, 'Unencrypted', 'Chưa mã hóa'), tone: 'warning' };
    case 'unsupported':
      return { label: t(lang, 'Unsupported', 'Không hỗ trợ'), tone: 'neutral' };
    default:
      return { label: state?.trim() || '—', tone: 'neutral' };
  }
}

export function formatPowerWatts(
  voltageMv: number | null | undefined,
  currentMa: number | null | undefined,
): string | null {
  if (voltageMv == null || currentMa == null || currentMa === 0) return null;
  const watts = (voltageMv / 1000) * (Math.abs(currentMa) / 1000);
  if (!Number.isFinite(watts) || watts < 0.05) return null;
  return `${watts.toFixed(1)} W`;
}
