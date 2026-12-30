import { Gauge, Globe } from 'lucide-react';
import { formatPrivateDnsStatus, t } from '../../lib/i18n';
import { useAppStore } from '../../store/useAppStore';
import type { PrivateDnsMode, SystemTweakAction } from '../../types/ipc';
import { AppleButton, AppleCard, AppleInput } from '../../components/AppleControls';

export function PrivateDnsPanel({
  customDns,
  setCustomDns,
  tweakBusy,
  onRequestTweak,
}: {
  customDns: string;
  setCustomDns: (v: string) => void;
  tweakBusy: boolean;
  onRequestTweak: (action: SystemTweakAction) => Promise<void>;
}) {
  const lang = useAppStore((s) => s.lang);
  const activeDevice = useAppStore((s) => s.activeDevice);
  const deviceHealth = useAppStore((s) => s.deviceHealth);
  const privateDnsUnsupported = activeDevice?.capabilities?.supportsPrivateDns === false;

  const activeDnsLabel = formatPrivateDnsStatus(
    deviceHealth?.privateDnsMode,
    deviceHealth?.privateDnsSpecifier,
    lang,
  );
  const animScaleLabel =
    deviceHealth?.windowAnimationScale != null
      ? `${deviceHealth.windowAnimationScale.toFixed(1)}×`
      : '-';

  const requestTweak = onRequestTweak;
  const handleApplyDnsPreset = (mode: PrivateDnsMode, hostname: string | null) => {
    void requestTweak({ kind: 'setPrivateDns', mode, hostname });
  };
  const handleApplyCustomDns = () => {
    const host = customDns.trim();
    if (!host) return;
    void requestTweak({ kind: 'setPrivateDns', mode: 'hostname', hostname: host });
  };

  return (
        <div
          aria-label={t(lang, 'System Tweaks', 'Tinh chỉnh hệ thống')}
          className="flex-1 min-h-0 overflow-y-auto pb-2"
        >
          <h2 className="type-section-label px-1 mb-1.5">
            {t(lang, 'System Tweaks', 'Tinh chỉnh nhanh')}
          </h2>
          <AppleCard padded={false} className="divide-y divide-[var(--border)]">
            {/* Private DNS */}
            <div className="px-4 py-3.5 flex flex-col gap-2.5">
              <div>
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div className="flex items-center gap-1.5 type-body font-medium text-[var(--text-primary)]">
                    <Globe size={14} className="text-[var(--accent)]" />
                    <span>
                      {t(
                        lang,
                        'System-Wide Ad Blocking (Private DNS)',
                        'Chặn quảng cáo toàn máy (Private DNS)',
                      )}
                    </span>
                  </div>
                  <span className="font-mono-code text-[13px] text-[var(--text-muted)]">
                    {activeDnsLabel}
                  </span>
                </div>
                <p className="type-footnote text-[var(--text-muted)] mt-1 leading-relaxed">
                  {t(
                    lang,
                    'Blocks banner ads and trackers inside apps, games, and browsers without installing a VPN app or draining battery. Switch back to "Automatic" anytime if a site or banking app fails to load.',
                    'Chặn banner quảng cáo và trình theo dõi trong ứng dụng, game và trình duyệt mà không cần cài thêm app VPN hay tốn pin. Bạn có thể chuyển về "Tự động" bất cứ lúc nào nếu một số trang không tải được.',
                  )}
                </p>
              </div>
              {privateDnsUnsupported && (
                <div className="rounded-[var(--radius-inner)] bg-[var(--warning-soft)] border border-[var(--warning)]/30 px-3 py-2 text-[12px] text-[var(--warning)]">
                  {t(
                    lang,
                    'Private DNS requires Android 9 (SDK 28) or newer and is not supported on this device.',
                    'Private DNS yêu cầu Android 9 (SDK 28) trở lên và không được hỗ trợ trên thiết bị này.',
                  )}
                </div>
              )}
              <div className="flex flex-wrap items-center gap-1.5">
                {(
                  [
                    ['hostname', 'dns.adguard-dns.com', 'AdGuard DNS'],
                    ['hostname', 'one.one.one.one', 'Cloudflare'],
                    ['hostname', 'dns.quad9.net', 'Quad9'],
                    ['opportunistic', null, t(lang, 'Automatic', 'Tự động')],
                    ['off', null, t(lang, 'Off', 'Tắt')],
                  ] as Array<[PrivateDnsMode, string | null, string]>
                ).map(([mode, host, label]) => {
                  const isActive =
                    mode === 'hostname'
                      ? deviceHealth?.privateDnsMode === 'hostname' &&
                        deviceHealth?.privateDnsSpecifier === host
                      : deviceHealth?.privateDnsMode === mode;
                  return (
                    <AppleButton
                      key={label}
                      variant={isActive ? 'toggle' : 'secondary'}
                      active={isActive}
                      aria-pressed={isActive}
                      size="compact"
                      disabled={tweakBusy || privateDnsUnsupported}
                      onClick={() => handleApplyDnsPreset(mode, host)}
                    >
                      {label}
                    </AppleButton>
                  );
                })}
              </div>
              <div className="flex items-center gap-2 pt-0.5">
                <AppleInput
                  type="text"
                  mono
                  value={customDns}
                  onChange={(e) => setCustomDns(e.target.value)}
                  onClear={() => setCustomDns('')}
                  placeholder={t(
                    lang,
                    'Custom DNS server (e.g. abc123.dns.nextdns.io)',
                    'Nhập máy chủ DNS riêng (vd: abc123.dns.nextdns.io)',
                  )}
                  aria-label={t(
                    lang,
                    'Custom DNS server',
                    'Nhập máy chủ DNS riêng',
                  )}
                  containerClassName="flex-1"
                />
                <AppleButton
                  variant="secondary"
                  disabled={tweakBusy || privateDnsUnsupported || !customDns.trim()}
                  onClick={handleApplyCustomDns}
                >
                  {t(lang, 'Set Host', 'Áp dụng')}
                </AppleButton>
              </div>

              <div className="rounded-[var(--radius-inner)] bg-[var(--bg-surface)] border border-[var(--hairline)] px-3.5 py-2 text-[12px] text-[var(--text-secondary)] space-y-1 leading-relaxed">
                <div>
                  <strong className="text-[var(--text-primary)]">AdGuard DNS:</strong>{' '}
                  {t(
                    lang,
                    'Blocks ads & trackers across most apps and websites (recommended).',
                    'Chặn quảng cáo & theo dõi trong hầu hết ứng dụng và web (khuyên dùng).',
                  )}
                </div>
                <div>
                  <strong className="text-[var(--text-primary)]">Cloudflare / Quad9:</strong>{' '}
                  {t(
                    lang,
                    'Faster browsing and phishing protection (does not block ads).',
                    'Tăng tốc mở mạng và chặn trang lừa đảo (không chặn quảng cáo).',
                  )}
                </div>
                <div>
                  <strong className="text-[var(--text-primary)]">
                    {t(lang, 'Automatic / Off:', 'Tự động / Tắt:')}
                  </strong>{' '}
                  {t(
                    lang,
                    'Restores your default Wi-Fi or mobile carrier DNS.',
                    'Dùng lại cấu hình mạng mặc định của Wi-Fi hoặc nhà mạng 4G/5G.',
                  )}
                </div>
              </div>
            </div>

            {/* Animation Speed (3 crisp options) */}
            <div className="px-4 py-3.5 flex flex-col gap-2.5">
              <div>
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div className="flex items-center gap-1.5 type-body font-medium text-[var(--text-primary)]">
                    <Gauge size={14} className="text-[var(--accent)]" />
                    <span>{t(lang, 'Screen Animation Speed', 'Tốc độ hiệu ứng màn hình')}</span>
                  </div>
                  <span className="font-mono-code text-[13px] text-[var(--text-muted)] tabular-nums">
                    {animScaleLabel}
                  </span>
                </div>
                <p className="type-footnote text-[var(--text-muted)] mt-1 leading-relaxed">
                  {t(
                    lang,
                    'Shortens transition animations when opening apps, switching screens, or pulling down notifications — makes your phone feel noticeably snappier without affecting battery or data.',
                    'Rút ngắn thời gian hiệu ứng chuyển cảnh khi mở ứng dụng, vuốt về màn hình chính hoặc kéo thanh thông báo — giúp máy phản hồi nhanh và mượt hơn rõ rệt mà không ảnh hưởng pin hay dữ liệu.',
                  )}
                </p>
              </div>
              <div className="flex flex-wrap items-center gap-1.5">
                {(
                  [
                    [0.5, t(lang, '0.5× Faster', '0.5× Nhanh hơn')],
                    [1, t(lang, '1× Default', '1× Mặc định')],
                    [0, t(lang, '0× Off', '0× Tắt hiệu ứng')],
                  ] as Array<[number, string]>
                ).map(([scale, label]) => {
                  const isActive =
                    deviceHealth?.windowAnimationScale != null &&
                    Math.abs(deviceHealth.windowAnimationScale - scale) < 0.05;
                  return (
                    <AppleButton
                      key={scale}
                      variant={isActive ? 'toggle' : 'secondary'}
                      active={isActive}
                      aria-pressed={isActive}
                      size="compact"
                      disabled={tweakBusy}
                      onClick={() =>
                        void requestTweak({
                          kind: 'setAnimationScales',
                          window: scale,
                          transition: scale,
                          animator: scale,
                        })
                      }
                    >
                      {label}
                    </AppleButton>
                  );
                })}
              </div>
              <p className="type-footnote text-[var(--text-muted)] leading-relaxed">
                {t(
                  lang,
                  'Recommended: "0.5× Faster" for instant response while keeping smooth motion. Pick "1× Default" anytime to restore factory animation speed.',
                  'Khuyên dùng "0.5× Nhanh hơn" để máy phản hồi tức thì mà vẫn giữ chuyển động mượt. Chọn "1× Mặc định" bất cứ lúc nào để khôi phục tốc độ ban đầu.',
                )}
              </p>
            </div>
          </AppleCard>
        </div>
  );
}
