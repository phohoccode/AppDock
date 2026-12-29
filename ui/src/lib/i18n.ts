import type {
  ClassificationConfidence,
  ClassificationTier,
  Language,
  PackageInstallState,
  PackageOrigin,
  PackageRowDto,
} from '../types/ipc';

export function t(lang: Language, en: string, vi: string): string {
  return lang === 'vi' ? vi : en;
}

/**
 * Returns true when a package's `recommended` rating comes solely from an external
 * community feed (UAD-NG) rather than AppDock's curated high-confidence catalog.
 */
export function isCommunityRecommended(
  row: Pick<PackageRowDto, 'tier' | 'sourceKind' | 'confidence'>,
): boolean {
  return (
    row.tier === 'recommended' &&
    (row.sourceKind === 'externalUadNg' || row.confidence === 'community')
  );
}

/**
 * Strict Safe-to-Clean eligibility gate:
 * - Never includes locked, disabled, or removed packages.
 * - By default (`includeCommunity = false`), ONLY admits high-confidence / verified
 *   bloatware & telemetry from AppDock's curated clean-room catalog.
 * - When the user explicitly opts in (`includeCommunity = true`), also admits community
 *   UAD-NG `Recommended` entries (still visibly labeled as community suggestions).
 */
export function isEligibleSafeToClean(
  row: Pick<PackageRowDto, 'safetyLocked' | 'state' | 'tier' | 'sourceKind' | 'confidence'>,
  includeCommunity: boolean,
): boolean {
  if (row.safetyLocked || row.state !== 'enabled' || row.tier !== 'recommended') {
    return false;
  }
  if (isCommunityRecommended(row)) {
    return includeCommunity;
  }
  if (row.confidence != null) {
    return row.confidence === 'verified' || row.confidence === 'high';
  }
  return true;
}

/** Effective tier used by the Safety Classification filter popover. */
export function effectiveFilterTier(
  row: Pick<PackageRowDto, 'tier' | 'sourceKind' | 'confidence'>,
  includeCommunity: boolean,
): ClassificationTier {
  if (isCommunityRecommended(row) && !includeCommunity) {
    return 'optional';
  }
  return row.tier;
}

/** User-facing safety badge label distinguishing AppDock-verified vs. UAD-NG community tips. */
export function rowTierLabel(
  row: Pick<PackageRowDto, 'tier' | 'sourceKind' | 'confidence'>,
  lang: Language,
): string {
  if (isCommunityRecommended(row)) {
    return t(lang, 'Optional (UAD)', 'Tùy chọn (UAD)');
  }
  return tierLabel(row.tier, lang);
}

/** Badge tooltip explaining provenance when a row is a community recommendation. */
export function rowTierTooltip(
  row: Pick<PackageRowDto, 'tier' | 'sourceKind' | 'confidence'>,
  lang: Language,
): string | undefined {
  if (isCommunityRecommended(row)) {
    return t(
      lang,
      'Suggested as Recommended by the UAD-NG community list (not verified by AppDock). Review carefully before disabling.',
      'Gợi ý từ cộng đồng UAD-NG (chưa qua kiểm chứng riêng của AppDock). Kiểm tra kỹ trước khi tắt.',
    );
  }
  return undefined;
}

export function confidenceLabel(
  confidence: ClassificationConfidence | undefined,
  lang: Language,
): string {
  switch (confidence) {
    case 'enforcedSafety':
      return t(lang, 'Enforced (Live Safety)', 'Bắt buộc (Bảo vệ trực tiếp)');
    case 'verified':
      return t(lang, 'Verified (AppDock)', 'Đã kiểm chứng (AppDock)');
    case 'high':
      return t(lang, 'High (AppDock)', 'Tin cậy cao (AppDock)');
    case 'medium':
      return t(lang, 'Medium', 'Trung bình');
    case 'community':
      return t(lang, 'Community (UAD-NG)', 'Cộng đồng (UAD-NG)');
    case 'unverified':
    default:
      return t(lang, 'Unverified', 'Chưa kiểm chứng');
  }
}

export function tierLabel(tier: ClassificationTier, lang: Language): string {
  switch (tier) {
    case 'recommended':
      return t(lang, 'Safe to Clean', 'Nên dọn');
    case 'optional':
      return t(lang, 'Optional', 'Tùy chọn');
    case 'advanced':
      return t(lang, 'Caution', 'Cẩn thận');
    case 'expert':
      return t(lang, 'High Risk', 'Cân nhắc kỹ');
    case 'unsafe':
      return t(lang, 'Protected', 'Được bảo vệ');
    case 'unknown':
      return t(lang, 'Unknown', 'Chưa rõ');
  }
}

export function stateLabel(state: PackageInstallState, lang: Language): string {
  switch (state) {
    case 'enabled':
      return t(lang, 'Active', 'Đang bật');
    case 'disabled':
      return t(lang, 'Disabled', 'Đã tắt');
    case 'uninstalledForUser':
      return t(lang, 'Removed', 'Đã gỡ');
  }
}

export function originLabel(origin: PackageOrigin, lang: Language): string {
  switch (origin) {
    case 'user':
      return t(lang, 'User App', 'Ứng dụng người dùng');
    case 'system':
      return t(lang, 'System App', 'Ứng dụng hệ thống');
    case 'updatedSystem':
      return t(lang, 'System App (Updated)', 'Hệ thống (Đã cập nhật)');
  }
}

export function shortOriginLabel(origin: PackageOrigin, lang: Language): string {
  return origin === 'user' ? t(lang, 'User', 'Người dùng') : t(lang, 'System', 'Hệ thống');
}

export function actionLabel(action: string, lang: Language): string {
  switch (action) {
    case 'disable':
    case 'Disable':
      return t(lang, 'Disable', 'Tắt');
    case 'enable':
    case 'Enable':
      return t(lang, 'Enable', 'Bật lại');
    case 'remove':
    case 'UninstallForUser':
      return t(lang, 'Remove', 'Gỡ bỏ');
    case 'removeKeepData':
    case 'uninstallKeepData':
    case 'UninstallForUser(keep_data)':
      return t(lang, 'Remove (Keep Data)', 'Gỡ bỏ (Giữ dữ liệu)');
    case 'restore':
    case 'RestoreExisting':
      return t(lang, 'Restore', 'Khôi phục');
    case 'resetUpdates':
    case 'UninstallSystemUpdate':
      return t(lang, 'Reset Updates', 'Gỡ cập nhật');
    default:
      return action;
  }
}

export function historyActionLabel(raw: string, lang: Language): string {
  if (raw.startsWith('UninstallForUser')) return t(lang, 'Removed', 'Đã gỡ');
  if (raw === 'Disable') return t(lang, 'Disabled', 'Đã tắt');
  if (raw === 'Enable') return t(lang, 'Enabled', 'Đã bật lại');
  if (raw === 'RestoreExisting') return t(lang, 'Restored', 'Đã khôi phục');
  if (raw === 'UninstallSystemUpdate') return t(lang, 'Reset updates', 'Gỡ cập nhật');
  return t(lang, 'Updated', 'Đã cập nhật');
}

export function progressVerb(action: string | null, lang: Language): string {
  switch (action) {
    case 'remove':
    case 'removeKeepData':
      return t(lang, 'Removing', 'Đang gỡ bỏ');
    case 'disable':
      return t(lang, 'Disabling', 'Đang tắt');
    case 'enable':
      return t(lang, 'Enabling', 'Đang bật lại');
    case 'restore':
      return t(lang, 'Restoring', 'Đang khôi phục');
    case 'resetUpdates':
      return t(lang, 'Resetting updates', 'Đang gỡ cập nhật');
    default:
      return t(lang, 'Processing', 'Đang xử lý');
  }
}

export function formatBytes(bytes: number): string {
  if (bytes >= 1024 * 1024 * 1024) return `${(bytes / (1024 * 1024 * 1024)).toFixed(1)} GB`;
  if (bytes >= 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  if (bytes >= 1024) return `${Math.round(bytes / 1024)} KB`;
  return `${bytes} B`;
}

export function formatFriendlyDate(iso: string, lang: Language): string {
  const parsed = new Date(iso);
  if (Number.isNaN(parsed.getTime())) return iso;
  const pad = (n: number) => String(n).padStart(2, '0');
  const hh = pad(parsed.getHours());
  const mm = pad(parsed.getMinutes());
  if (lang === 'vi') {
    return `${pad(parsed.getDate())}/${pad(parsed.getMonth() + 1)}/${parsed.getFullYear()} · ${hh}:${mm}`;
  }
  const months = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];
  return `${months[parsed.getMonth()]} ${pad(parsed.getDate())}, ${parsed.getFullYear()} · ${hh}:${mm}`;
}

export const APP_VERSION = '2.1.0';
export const APPDOCK_REPO_URL = 'https://github.com/phohoccode/AppDock';
export const APPDOCK_RELEASES_URL = 'https://github.com/phohoccode/AppDock/releases';

export const UAD_NG_NOTICE_EN =
  'Optional community app dictionary from Universal Android Debloater Next Generation (GPL-3.0). Adds descriptions and safety labels locally only when you agree - never disables apps on its own.';
export const UAD_NG_NOTICE_VI =
  'Từ điển cộng đồng từ Universal Android Debloater Next Generation (giấy phép GPL-3.0). Chỉ tải về máy khi bạn đồng ý để bổ sung mô tả và nhãn an toàn - không tự tắt hay gỡ ứng dụng.';
