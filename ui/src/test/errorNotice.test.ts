import { describe, expect, it, vi } from 'vitest';
import { containsRawTechnicalError, formatErrorNotice } from '../lib/errorNotice';
import { createInitialStoreState, useAppStore } from '../store/useAppStore';

describe('Toast error sanitizer (EN/VI bilingual, zero raw technical leaks)', () => {
  it('maps common Rust, ADB, Wi-Fi, APK, and OEM errors to friendly EN and VI messages', () => {
    const cases: Array<{ raw: string; expectEn: RegExp; expectVi: RegExp }> = [
      {
        raw: 'ADB error: device unauthorized (check phone)',
        expectEn: /Allow/i,
        expectVi: /Cho phép/i,
      },
      {
        raw: 'Invalid core state: Transport error during pm clear timed out after 20s',
        expectEn: /longer than expected/i,
        expectVi: /nhiều thời gian hơn/i,
      },
      {
        raw: 'cannot connect to 192.168.1.9:5555: actively refused',
        expectEn: /Wireless debugging/i,
        expectVi: /Gỡ lỗi không dây/i,
      },
      {
        raw: 'Failed to pair 192.168.1.9:37123: wrong password',
        expectEn: /6-digit code/i,
        expectVi: /mã 6 số/i,
      },
      {
        raw: 'INSTALL_FAILED_VERSION_DOWNGRADE',
        expectEn: /newer version/i,
        expectVi: /phiên bản mới hơn/i,
      },
      {
        raw: 'INSTALL_FAILED_UPDATE_INCOMPATIBLE: signatures do not match',
        expectEn: /different signature/i,
        expectVi: /khác chữ ký/i,
      },
      {
        raw: 'DEEP_SLEEPING_APP (enabled=4 / auto_disabler)',
        expectEn: /Deep Sleep/i,
        expectVi: /Nghỉ sâu/i,
      },
      {
        raw: 'No disabled or removed system packages need restoring for OTA.',
        expectEn: /need restoring/i,
        expectVi: /cần khôi phục/i,
      },
      {
        raw: 'Tweak plan not found or already executed. Please preview again.',
        expectEn: /confirmation expired/i,
        expectVi: /hết hạn/i,
      },
      {
        raw: 'Update check task failed: ureq::Error(DnsFailed)',
        expectEn: /internet connection/i,
        expectVi: /mạng Internet/i,
      },
      {
        raw: 'Access is denied. (os error 5)',
        expectEn: /denied access/i,
        expectVi: /Không có quyền/i,
      },
    ];

    for (const c of cases) {
      const out = formatErrorNotice(c.raw);
      expect(out.en).toMatch(c.expectEn);
      expect(out.vi).toMatch(c.expectVi);
      expect(out.en).not.toBe(out.vi);
      expect(containsRawTechnicalError(out.en)).toBe(false);
      expect(containsRawTechnicalError(out.vi)).toBe(false);
    }
  });

  it('never leaks unrecognized technical/English errors into Vietnamese toasts', () => {
    const warnSpy = vi.spyOn(console, 'warn').mockImplementation(() => {});
    try {
      const raw = 'panicked at crates/appdock-core/src/exec.rs:99: Os { code: 10054, kind: Other }';
      const out = formatErrorNotice(raw);
      expect(out.en).not.toContain('10054');
      expect(out.vi).not.toContain('10054');
      expect(out.vi).not.toContain('panicked');
      expect(out.vi).not.toContain('appdock-core');
      expect(out.en).not.toBe(out.vi);
      expect(out.vi).toContain('Không thể hoàn tất thao tác');
    } finally {
      warnSpy.mockRestore();
    }
  });

  it('sanitizes error toasts even when en and vi differ if technical traces leak inside them', () => {
    useAppStore.setState(createInitialStoreState({ lang: 'vi', reducedEffects: true }));
    useAppStore.getState().pushToast({
      level: 'error',
      en: 'Could not stop app: java.lang.SecurityException: Permission Denial',
      vi: 'Không thể buộc dừng: java.lang.SecurityException: Permission Denial',
    });

    const toasts = useAppStore.getState().toasts;
    expect(toasts).toHaveLength(1);
    expect(toasts[0].vi).not.toContain('SecurityException');
    expect(toasts[0].en).not.toContain('SecurityException');
    expect(toasts[0].vi).toContain('Hãng điện thoại');
  });
});
