import { formatBytes } from '../../lib/i18n';

export function formatKb(kb: number | null | undefined): string {
  if (kb == null || kb < 0) return '-';
  return formatBytes(kb * 1024);
}

export function pct(used: number | null, total: number | null): number {
  if (used == null || total == null || total <= 0) return 0;
  return Math.max(0, Math.min(100, Math.round((used / total) * 100)));
}
