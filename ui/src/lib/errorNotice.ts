/**
 * Centralized error & notification sanitizer so internal Rust / ADB / OS / network
 * errors are never dumped raw into user-facing English/Vietnamese toasts.
 */

const RAW_TECHNICAL_PATTERN =
  /(invalid core state:|safety engine error:|adb error:|store error:|transport error:|securityexception|illegalstateexception|nullpointerexception|delete_failed_|install_failed_|install_parse_failed|failure \[-?\d+\]|os \{|os error \d+|exit status|exit_code=|ureq::|sqlite|rusqlite|toctou|post-condition mismatch|manage_app_ops_modes|standby_exempted|deep_sleeping_app|not_installed_for_user|__tauri_internals__|panicked at|stack backtrace|adb\.exe)/i;

/**
 * Defense-in-depth detector for error notices that accidentally embed raw stack traces,
 * Rust error wrappers, Android exception names, or OS error codes.
 */
export function containsRawTechnicalError(text: string): boolean {
  return RAW_TECHNICAL_PATTERN.test(text);
}

export function formatErrorNotice(rawInput: unknown): { en: string; vi: string } {
  const original = String(rawInput ?? '').trim();
  if (!original) {
    return {
      en: 'Action could not be completed. Please try again.',
      vi: 'Không thể hoàn tất thao tác. Vui lòng thử lại.',
    };
  }

  // Strip internal Rust error wrappers (`Invalid core state:`, `Safety engine error:`, etc.)
  const cleaned = original
    .replace(
      /^(Invalid core state|Safety engine error|ADB error|Store error|Transport error|Execution blocked\/failed|Dynamic safety check failed|Update check task failed|APK inspection task failed|Profile load failed|Snapshot load failed|Undo proposal failed):\s*/i,
      '',
    )
    .trim();
  const lower = cleaned.toLowerCase();
  const origLower = original.toLowerCase();

  // 1. Device authorization & connection state
  if (lower.includes('unauthorized')) {
    return {
      en: 'Please unlock your phone and tap Allow on the USB debugging prompt.',
      vi: 'Hãy mở khóa điện thoại và bấm Cho phép trên thông báo gỡ lỗi USB.',
    };
  }

  if (lower.includes('timed out') || lower.includes('timeout')) {
    return {
      en: 'This operation took longer than expected. If your phone is still processing a large app, wait a few seconds and check again.',
      vi: 'Thao tác mất nhiều thời gian hơn dự kiến. Nếu điện thoại đang xử lý ứng dụng lớn, hãy đợi vài giây rồi kiểm tra lại.',
    };
  }

  if (
    lower.includes('device offline') ||
    lower.includes('device not found') ||
    lower.includes('no devices/emulators') ||
    lower.includes('connection reset') ||
    lower.includes('broken pipe') ||
    lower.includes('closed connection') ||
    lower.includes('is no longer connected')
  ) {
    return {
      en: 'Lost connection to your phone. Check your USB cable or Wi-Fi connection and try again.',
      vi: 'Mất kết nối với điện thoại. Hãy kiểm tra lại cáp USB hoặc Wi-Fi rồi thử lại.',
    };
  }

  if (
    lower.includes('connect a usb android device') ||
    lower.includes('not connected over usb')
  ) {
    return {
      en: 'Connect your phone with a USB cable first to enable Wi-Fi mode.',
      vi: 'Hãy cắm cáp USB kết nối điện thoại trước khi bật chế độ Wi-Fi.',
    };
  }

  if (
    lower.includes('connect a device') ||
    lower.includes('select an android device') ||
    lower.includes('select a device') ||
    lower.includes('no device selected') ||
    lower.includes('no active device')
  ) {
    return {
      en: 'Connect and select an Android device first.',
      vi: 'Vui lòng kết nối và chọn một thiết bị Android trước.',
    };
  }

  if (lower.includes('device identity mismatch')) {
    return {
      en: 'The connected phone changed unexpectedly. Refresh devices and try again.',
      vi: 'Thiết bị kết nối vừa thay đổi ngoài dự kiến. Hãy làm mới danh sách thiết bị rồi thử lại.',
    };
  }

  if (
    lower.includes('adb client unavailable') ||
    lower.includes('adb executable') ||
    lower.includes('cannot find adb') ||
    lower.includes('failed to start daemon')
  ) {
    return {
      en: 'Phone connection service is not ready. Close other Android tools and try again.',
      vi: 'Dịch vụ kết nối điện thoại chưa sẵn sàng. Hãy đóng các công cụ quản lý Android khác rồi thử lại.',
    };
  }

  // 2. Wireless & QR pairing
  if (lower.includes('enter both the pairing') || lower.includes('6-digit pairing code')) {
    return {
      en: 'Enter both the IP:Port address and the 6-digit pairing code shown on your phone.',
      vi: 'Vui lòng nhập đủ địa chỉ IP:Cổng và mã ghép đôi 6 số hiện trên điện thoại.',
    };
  }

  if (lower.includes('enter an ip:port') || lower.includes('tcp/ip port must be non-zero')) {
    return {
      en: 'Enter a valid IP:Port address shown on your device (for example 192.168.1.42:5555).',
      vi: 'Vui lòng nhập đúng địa chỉ IP:Cổng hiển thị trên máy (ví dụ 192.168.1.42:5555).',
    };
  }

  if (
    lower.includes('failed to pair') ||
    lower.includes('wrong password') ||
    (lower.includes('pair') && lower.includes('rejected'))
  ) {
    return {
      en: 'Wireless pairing failed. Check the IP:Port and 6-digit code on your phone and make sure both devices use the same Wi-Fi.',
      vi: 'Ghép đôi không dây thất bại. Hãy kiểm tra lại địa chỉ IP:Cổng, mã 6 số trên điện thoại và đảm bảo cùng mạng Wi-Fi.',
    };
  }

  if (
    lower.includes('cannot connect to') ||
    lower.includes('failed to connect') ||
    lower.includes('connection refused') ||
    lower.includes('actively refused') ||
    lower.includes('unreachable')
  ) {
    return {
      en: 'Could not connect over Wi-Fi. Make sure Wireless debugging is on, both devices share the same Wi-Fi, and the IP:Port is correct.',
      vi: 'Không thể kết nối qua Wi-Fi. Hãy đảm bảo đã bật Gỡ lỗi không dây, cùng mạng Wi-Fi và nhập đúng địa chỉ IP:Cổng.',
    };
  }

  // 3. Confirmation / Preview / Selection guards
  if (
    lower.includes('expired or already used') ||
    lower.includes('plan expired') ||
    lower.includes('tweak plan not found') ||
    lower.includes('already executed')
  ) {
    return {
      en: 'This confirmation expired. Please review the action again.',
      vi: 'Phiên xác nhận đã hết hạn. Vui lòng mở lại để kiểm tra trước khi áp dụng.',
    };
  }

  if (lower.includes('no apk files selected')) {
    return {
      en: 'Choose at least one APK or XAPK file first.',
      vi: 'Vui lòng chọn ít nhất một tệp APK hoặc XAPK trước.',
    };
  }

  if (
    lower.includes('select at least one app') ||
    lower.includes('no apps selected for dry run')
  ) {
    return {
      en: 'Select at least one app first.',
      vi: 'Vui lòng chọn ít nhất một ứng dụng trước.',
    };
  }

  if (lower.includes('explicit gpl-3.0 consent')) {
    return {
      en: 'Please confirm the community database notice before downloading.',
      vi: 'Vui lòng xác nhận đồng ý trước khi tải cơ sở dữ liệu cộng đồng.',
    };
  }

  if (lower.includes('aggressive tamed mode requires explicit confirmation')) {
    return {
      en: 'Please confirm before applying the maximum activity limit.',
      vi: 'Vui lòng xác nhận trước khi áp dụng mức giới hạn hoạt động tối đa.',
    };
  }

  if (lower.includes('protection probes are not loaded')) {
    return {
      en: 'AppDock is still checking device safety protections. Wait a moment and try again.',
      vi: 'AppDock đang hoàn tất kiểm tra lớp bảo vệ của máy. Hãy đợi giây lát rồi thử lại.',
    };
  }

  if (origLower.includes('dynamic safety check failed')) {
    return {
      en: 'Could not verify essential system apps on your phone. Check the connection and try again.',
      vi: 'Chưa thể kiểm tra các thành phần hệ thống cốt lõi trên máy. Hãy kiểm tra kết nối rồi thử lại.',
    };
  }

  // 4. Pre-OTA / Post-OTA / Recovery
  if (lower.includes('no disabled or removed system packages need restoring')) {
    return {
      en: 'No disabled or removed system apps need restoring before updating.',
      vi: 'Hiện không có ứng dụng hệ thống nào cần khôi phục trước khi cập nhật.',
    };
  }

  if (lower.includes('pre-ota checkpoint are already in their target state')) {
    return {
      en: 'All apps from this checkpoint are already in their expected state.',
      vi: 'Tất cả ứng dụng trong mốc lưu này đã ở đúng trạng thái mong muốn.',
    };
  }

  // 5. Android OEM / Safety / Deep Sleep / Activity Limits
  if (lower.includes('manage_app_ops_modes')) {
    return {
      en: 'Your phone blocked this control. Turn on "Disable permission monitoring" in Developer options and try again.',
      vi: 'Điện thoại đang chặn thay đổi này. Hãy bật "Tắt giám sát quyền" trong Tùy chọn nhà phát triển rồi thử lại.',
    };
  }

  if (lower.includes('standby_exempted')) {
    return {
      en: 'Android keeps this app at System Priority and does not allow restricting its background activity.',
      vi: 'Hệ thống đang ưu tiên ứng dụng này nên không cho phép hạ mức chạy nền.',
    };
  }

  if (lower.includes('deep_sleeping_app')) {
    return {
      en: 'This app is in Deep Sleep mode. Open it directly on your phone to wake it up.',
      vi: 'Ứng dụng đang ở chế độ Nghỉ sâu. Hãy mở trực tiếp ứng dụng trên điện thoại để đánh thức.',
    };
  }

  if (
    lower.includes('hard-blocked') ||
    lower.includes('cannot be tamed') ||
    lower.includes('protected core') ||
    lower.includes('essential system') ||
    lower.includes('active launcher') ||
    lower.includes('active ime') ||
    lower.includes('active webview')
  ) {
    return {
      en: 'This essential system app is protected by AppDock to keep your phone safe.',
      vi: 'Ứng dụng hệ thống cốt lõi này đang được AppDock bảo vệ để tránh lỗi máy.',
    };
  }

  if (
    lower.includes('delete_failed_device_policy_manager')
  ) {
    return {
      en: 'This app is locked by a work or school device administrator.',
      vi: 'Ứng dụng này đang bị khóa bởi quản trị thiết bị (công ty hoặc trường học).',
    };
  }

  if (
    lower.includes('delete_failed_user_restricted') ||
    lower.includes('delete_failed_internal_error') ||
    lower.includes('failure [-1000]') ||
    lower.includes('securityexception') ||
    lower.includes('insufficient shell permissions')
  ) {
    return {
      en: 'Your phone manufacturer blocked this action from a computer.',
      vi: 'Hãng điện thoại đã khóa thao tác này từ máy tính.',
    };
  }

  if (lower.includes('toctou') || lower.includes('expected before_state')) {
    return {
      en: 'This app changed state on your phone before applying. Refresh the list and try again.',
      vi: 'Trạng thái ứng dụng vừa thay đổi trên điện thoại. Hãy làm mới danh sách rồi thử lại.',
    };
  }

  if (
    lower.includes('not_installed_for_user') ||
    lower.includes('not found on active profile') ||
    lower.includes('unknown package')
  ) {
    return {
      en: 'This app is no longer installed on the active profile.',
      vi: 'Ứng dụng này không còn trên hồ sơ hiện tại.',
    };
  }

  // 6. APK / XAPK installation errors
  if (lower.includes('install_failed_version_downgrade')) {
    return {
      en: 'A newer version of this app is already installed on your phone.',
      vi: 'Trên điện thoại đã cài phiên bản mới hơn của ứng dụng này.',
    };
  }

  if (
    lower.includes('install_failed_update_incompatible') ||
    lower.includes('signatures do not match')
  ) {
    return {
      en: 'This APK has a different signature than the installed app. Uninstall the existing version first.',
      vi: 'Tệp APK này khác chữ ký với bản đang cài. Hãy gỡ bản cũ trên máy trước khi cài lại.',
    };
  }

  if (
    lower.includes('install_failed_insufficient_storage') ||
    lower.includes('no space left') ||
    lower.includes('not enough space')
  ) {
    return {
      en: 'Not enough free storage space. Free up some space and try again.',
      vi: 'Không đủ dung lượng trống. Hãy giải phóng thêm bộ nhớ rồi thử lại.',
    };
  }

  if (lower.includes('install_failed_no_matching_abis')) {
    return {
      en: 'This APK is not compatible with your phone processor.',
      vi: 'Tệp APK này không tương thích với chip xử lý của điện thoại.',
    };
  }

  if (
    lower.includes('install_parse_failed') ||
    lower.includes('invalid apk') ||
    lower.includes('zip archive') ||
    lower.includes('missing androidmanifest') ||
    lower.includes('unsupported extension') ||
    lower.includes('no valid apk')
  ) {
    return {
      en: 'The selected file is not a valid or complete APK/XAPK package.',
      vi: 'Tệp đã chọn không phải gói APK/XAPK hợp lệ hoặc đã bị hỏng.',
    };
  }

  // 7. External links, update checks, network, filesystem
  if (lower.includes('disallowed external url')) {
    return {
      en: 'This external link is not allowed to open.',
      vi: 'Liên kết ngoài này không được phép mở.',
    };
  }

  if (lower.includes('rate limit') || lower.includes('429')) {
    return {
      en: 'Too many requests right now. Please wait a few minutes and try again.',
      vi: 'Quá nhiều yêu cầu liên tiếp. Hãy đợi vài phút rồi thử lại.',
    };
  }

  if (
    origLower.includes('update check') ||
    lower.includes('dns') ||
    lower.includes('tls') ||
    lower.includes('ssl') ||
    lower.includes('network') ||
    lower.includes('http status') ||
    lower.includes('ureq') ||
    lower.includes('failed to fetch')
  ) {
    return {
      en: 'Could not reach the server. Check your internet connection and try again.',
      vi: 'Không thể kết nối máy chủ. Hãy kiểm tra mạng Internet rồi thử lại.',
    };
  }

  if (
    lower.includes('permission denied') ||
    lower.includes('access is denied') ||
    lower.includes('os error 5')
  ) {
    return {
      en: 'Windows denied access to the selected file or folder. Try choosing another location.',
      vi: 'Không có quyền truy cập vào tệp hoặc thư mục đã chọn. Hãy thử chọn vị trí khác.',
    };
  }

  if (
    lower.includes('no such file') ||
    lower.includes('cannot find the file') ||
    lower.includes('cannot find the path') ||
    lower.includes('os error 2') ||
    lower.includes('os error 3')
  ) {
    return {
      en: 'The selected file or folder could not be found.',
      vi: 'Không tìm thấy tệp hoặc thư mục đã chọn.',
    };
  }

  // Never leak raw technical / untranslated errors into user-facing toasts.
  if (typeof console !== 'undefined' && typeof console.warn === 'function') {
    console.warn('[AppDock error]', original);
  }
  return {
    en: 'Action could not be completed. Check your phone connection and try again.',
    vi: 'Không thể hoàn tất thao tác. Hãy kiểm tra kết nối điện thoại rồi thử lại.',
  };
}
