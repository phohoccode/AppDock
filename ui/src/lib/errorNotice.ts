/**
 * Centralized error & notification sanitizer so internal Rust / ADB errors
 * are never dumped raw into user-facing Vietnamese/English toasts.
 */
export function formatErrorNotice(rawInput: unknown): { en: string; vi: string } {
  const original = String(rawInput ?? '').trim();
  if (!original) {
    return {
      en: 'An unexpected error occurred. Please try again.',
      vi: 'Đã xảy ra lỗi không mong muốn. Vui lòng thử lại.',
    };
  }

  // Strip internal Rust error wrappers (`Invalid core state:`, `Safety engine error:`, etc.)
  const cleaned = original
    .replace(/^(Invalid core state|Safety engine error|ADB error|Store error|Transport error):\s*/i, '')
    .trim();
  const lower = cleaned.toLowerCase();

  if (lower.includes('timed out') || lower.includes('timeout')) {
    return {
      en: 'This operation took longer than expected. If your phone is still processing a large app, wait a few seconds and check again.',
      vi: 'Thao tác mất nhiều thời gian hơn dự kiến. Nếu điện thoại đang xử lý ứng dụng lớn, hãy đợi vài giây rồi kiểm tra lại.',
    };
  }

  if (lower.includes('expired or already used') || lower.includes('plan expired')) {
    return {
      en: 'This confirmation expired. Please review the action again.',
      vi: 'Phiên xác nhận đã hết hạn. Vui lòng mở lại để kiểm tra trước khi áp dụng.',
    };
  }

  if (
    lower.includes('connect a device') ||
    lower.includes('select an android device') ||
    lower.includes('no device selected')
  ) {
    return {
      en: 'Connect and select an Android device first.',
      vi: 'Vui lòng kết nối và chọn một thiết bị Android trước.',
    };
  }

  if (
    lower.includes('device offline') ||
    lower.includes('device not found') ||
    lower.includes('connection reset') ||
    lower.includes('broken pipe') ||
    lower.includes('connection refused')
  ) {
    return {
      en: 'Lost connection to the phone. Check your USB cable or Wi-Fi connection and try again.',
      vi: 'Mất kết nối với điện thoại. Hãy kiểm tra lại cáp USB hoặc Wi-Fi rồi thử lại.',
    };
  }

  if (lower.includes('manage_app_ops_modes')) {
    return {
      en: 'Your phone blocked this control. Turn on "Disable permission monitoring" in Developer options and try again.',
      vi: 'Điện thoại đang chặn thay đổi này. Hãy bật "Tắt giám sát quyền" trong Tùy chọn nhà phát triển rồi thử lại.',
    };
  }

  if (lower.includes('standby_exempted')) {
    return {
      en: 'Android keeps this app at System Priority and does not allow restricting its standby bucket.',
      vi: 'Hệ thống đang ưu tiên ứng dụng này nên không cho phép hạ mức chạy nền.',
    };
  }

  if (
    lower.includes('hard-blocked') ||
    lower.includes('cannot be tamed') ||
    lower.includes('protected core') ||
    lower.includes('essential system')
  ) {
    return {
      en: 'This essential system app is protected by AppDock Safety Engine and cannot be modified.',
      vi: 'Ứng dụng hệ thống cốt lõi này đang được AppDock bảo vệ để tránh lỗi máy.',
    };
  }

  if (lower.includes('delete_failed_user_restricted') || lower.includes('securityexception')) {
    return {
      en: 'Your phone manufacturer blocked this action over ADB.',
      vi: 'Hãng điện thoại đã khóa thao tác này qua kết nối máy tính.',
    };
  }

  if (lower.includes('select at least one app')) {
    return {
      en: 'Select at least one app first.',
      vi: 'Vui lòng chọn ít nhất một ứng dụng trước.',
    };
  }

  return {
    en: cleaned,
    vi: cleaned,
  };
}
