import type { SiteCopy } from './types';

export const vi: SiteCopy = {
  meta: {
    title: 'AppDock — Điện thoại Android của bạn. Quyền kiểm soát của bạn.',
    description:
      'Phần mềm miễn phí, mã nguồn mở cho Windows giúp quản lý ứng dụng Android, gỡ ứng dụng rác an toàn, tìm app gây quảng cáo nổi và cài/xuất APK không cần root.',
    ogTitle: 'AppDock — Quản lý gọn hơn. Dọn rác an toàn hơn.',
    ogDescription:
      'Phần mềm quản lý và dọn ứng dụng rác Android miễn phí cho Windows. Không cần root, không theo dõi, kiểm tra an toàn trước khi chạy.',
  },
  nav: {
    skipToContent: 'Chuyển tới nội dung chính',
    features: 'Tính năng',
    safety: 'An toàn',
    docs: 'Tài liệu',
    changelog: 'Changelog',
    github: 'GitHub',
    download: 'Tải về',
    themeLabel: 'Giao diện màu',
    themeSystem: 'Hệ thống',
    themeLight: 'Sáng',
    themeDark: 'Tối',
    languageLabel: 'Ngôn ngữ',
    openMenu: 'Mở menu điều hướng',
    closeMenu: 'Đóng menu điều hướng',
  },
  hero: {
    slogan: 'Manage smarter. Debloat safer.',
    headline: 'Your Android.\nYour rules.',
    supporting:
      'Quản lý ứng dụng Android, dọn ứng dụng rác cài sẵn an toàn và kiểm tra tình trạng máy từ Windows — không cần root.',
    primaryCta: 'Tải cho Windows',
    secondaryCta: 'Xem trên GitHub',
    metaLine: 'Windows 10/11 (64-bit) · Mã nguồn mở · Không theo dõi',
    screenshotAlt:
      'Màn hình chính AppDock hiển thị danh sách ứng dụng Android, nhãn Nên dọn và chi tiết từng ứng dụng',
    zoomHint: 'Bấm vào ảnh để phóng to',
    trust: [
      { label: 'Mã nguồn mở', detail: 'MIT & Apache-2.0' },
      { label: 'Không cần Root', detail: 'Kết nối qua USB & Wi-Fi' },
      { label: 'Chạy cục bộ', detail: 'Lưu ngay trên máy tính' },
      { label: 'Nhẹ và mượt', detail: 'Ứng dụng Windows gọn nhẹ' },
      { label: 'Không theo dõi', detail: 'Không thu thập dữ liệu' },
    ],
  },
  showcase: {
    eyebrow: 'Bên trong AppDock',
    heading: 'Xem nhanh từng màn hình làm gì.',
    subheading:
      'Chuyển qua các công cụ chính ngoài danh sách Ứng dụng. Bấm vào ảnh để phóng to xem rõ chữ.',
    simulatedNote:
      'Ảnh chụp thật từ AppDock v1.0.0 để xem trước (trình duyệt không kết nối điện thoại).',
    zoomLabel: 'Phóng to',
    closeZoomLabel: 'Đóng ảnh phóng to',
    tabs: [
      {
        id: 'system',
        label: 'Bắt quảng cáo & RAM',
        caption:
          'Tìm đúng ứng dụng vừa bật quảng cáo toàn màn hình, xem pin, RAM, ứng dụng đang chạy hoặc bật Private DNS (chặn quảng cáo) chỉ với một bấm.',
      },
      {
        id: 'safety',
        label: 'Xem lại thay đổi',
        caption:
          'Trước khi tắt hay gỡ app, AppDock luôn hiện bảng xem trước: ứng dụng hệ thống quan trọng được bỏ qua tự động, kèm lệnh sao chép được.',
      },
      {
        id: 'recovery',
        label: 'Khôi phục & Hoàn tác',
        caption:
          'Các ứng dụng hệ thống đã tắt hoặc gỡ được lưu trong lịch sử ngay trên máy để bật lại từng app hoặc hoàn tác cả nhóm bất cứ lúc nào.',
      },
      {
        id: 'settings',
        label: 'Kết nối Wi-Fi',
        caption:
          'Ghép đôi điện thoại Android 11+ qua Wi-Fi bằng mã 6 số. Dùng chung kết nối ADB hiện có, không xung đột với Android Studio hay công cụ khác.',
      },
    ],
  },
  features: {
    eyebrow: 'Tính năng chính',
    heading: 'AppDock giúp bạn làm được gì.',
    items: [
      {
        tag: 'Dọn Bloatware',
        title: 'Danh mục Nên dọn chọn lọc kỹ',
        description:
          'Mặc định chỉ gợi ý 416 ứng dụng rác đã kiểm chứng sẵn. Gợi ý cộng đồng (UAD-NG) tách riêng và chỉ bật khi bạn đồng ý.',
      },
      {
        tag: 'Chẩn đoán',
        title: 'Bắt quảng cáo nổi & kiểm tra RAM',
        description:
          'Tìm đúng ứng dụng đang hiện đè lên màn hình khi quảng cáo bật lên, xem ứng dụng ngốn nhiều RAM nhất, buộc dừng hoặc chặn chạy ngầm.',
      },
      {
        tag: 'Tệp APK',
        title: 'Cài & xuất .apk, .apks, .xapk, .apkm',
        description:
          'Kiểm tra tệp cài đặt an toàn trước khi cài, hỗ trợ cả gói nhiều phần (.apks, .xapk, .apkm). Xuất nhanh tệp APK về máy tính.',
      },
      {
        tag: 'Quyền ứng dụng',
        title: 'Bật/tắt quyền & xóa bộ nhớ tạm',
        description:
          'Bật hoặc tắt quyền truy cập của từng ứng dụng, cảnh báo app cài ngoài có quyền vẽ đè màn hình và xóa riêng bộ nhớ tạm trên Android 13+ không mất dữ liệu.',
      },
      {
        tag: 'Kết nối',
        title: 'USB & Kết nối Wi-Fi Android 11+',
        description:
          'Tự tìm điện thoại chung mạng Wi-Fi, không bị hiện trùng khi vừa cắm cáp vừa bật Wi-Fi và tách rõ hồ sơ cá nhân với Hồ sơ công việc.',
      },
      {
        tag: 'Nâng cao',
        title: 'Hỗ trợ dòng lệnh (CLI)',
        description:
          'Dành cho người dùng thích thao tác nhanh bằng dòng lệnh: quét máy, xem trước thay đổi, tắt/gỡ ứng dụng và xuất APK với cùng lớp bảo vệ an toàn.',
      },
    ],
  },
  safetySection: {
    eyebrow: 'An toàn & Khôi phục',
    heading: 'Kiểm tra kỹ trước khi chạy.',
    subheading:
      'Mọi thao tác thay đổi ứng dụng đều đi qua bước kiểm tra an toàn trước khi tác động lên điện thoại.',
    pipeline: [
      { step: '01', title: 'Quét máy', detail: 'Đọc danh sách ứng dụng và hồ sơ trên máy.' },
      { step: '02', title: 'Kiểm tra', detail: 'Đối chiếu danh sách chặn và dịch vụ đang dùng.' },
      { step: '03', title: 'Xem trước', detail: 'Hiện rõ từng thay đổi và mục được bảo vệ.' },
      { step: '04', title: 'Thực hiện', detail: 'Lưu trạng thái trước rồi mới chạy thay đổi.' },
      { step: '05', title: 'Xác nhận', detail: 'Đọc lại kết quả thật và báo nếu hãng máy chặn.' },
      { step: '06', title: 'Khôi phục', detail: 'Bật lại app hệ thống hoặc hoàn tác (Ctrl+H).' },
    ],
    pillars: [
      {
        title: 'Khóa ứng dụng cốt lõi',
        description:
          'Các thành phần thiết yếu — khởi động máy, giao diện hệ thống, Cài đặt, Nghe gọi và dịch vụ lõi của hãng — luôn bị khóa, kể cả trong Chế độ Chuyên gia.',
      },
      {
        title: 'Bảo vệ trực tiếp theo máy',
        description:
          'Trước mỗi lần dọn, AppDock kiểm tra màn hình chính, bàn phím, trình hiển thị web và quản lý máy đang dùng. Nếu không đọc được, các nút gỡ sẽ tự khóa.',
      },
      {
        title: 'Tự lưu lịch sử chống gián đoạn',
        description:
          'Mọi thay đổi được ghi lại trước khi chạy. Nếu tụt cáp hoặc rớt Wi-Fi giữa chừng, AppDock dừng ngay và đánh dấu mục cần kiểm tra lại.',
      },
    ],
    honestyTitle: 'Những giới hạn cần biết trước',
    honestyItems: [
      'Gỡ ứng dụng bạn tự cài sẽ xóa vĩnh viễn dữ liệu cá nhân bên trong ứng dụng, không thể hoàn tác.',
      'Xuất APK chỉ lưu tệp cài đặt, không sao lưu tin nhắn, ảnh hay tài khoản đăng nhập.',
      'Một số hãng (như OPPO) chặn gỡ hoặc chặn chạy ngầm app hệ thống. AppDock sẽ báo rõ lý do thay vì im lặng.',
    ],
  },
  howItWorks: {
    eyebrow: 'Bắt đầu',
    heading: 'Dùng trong 3 bước.',
    steps: [
      {
        number: '01',
        title: 'Kết nối điện thoại',
        description:
          'Bật Gỡ lỗi USB rồi cắm cáp (chế độ Truyền tệp), hoặc ghép đôi qua Wi-Fi trên Android 11+.',
      },
      {
        number: '02',
        title: 'Xem và chọn ứng dụng',
        description:
          'Lọc mục Nên dọn, đọc mô tả rõ ràng, xem quyền ứng dụng hoặc quét quảng cáo nổi và RAM.',
      },
      {
        number: '03',
        title: 'Kiểm tra rồi áp dụng',
        description:
          'Xem lại toàn bộ thay đổi trước khi áp dụng. Cần lấy lại app hệ thống chỉ cần mở Khôi phục (Ctrl+H).',
      },
    ],
    usbLinkLabel: 'Hướng dẫn bật Gỡ lỗi USB',
    wirelessLinkLabel: 'Hướng dẫn Gỡ lỗi không dây (Android 11+)',
  },
  techPrivacy: {
    eyebrow: 'Mã nguồn mở & Quyền riêng tư',
    heading: 'Mã nguồn mở, chạy ngay trên máy tính.',
    subheading:
      'Giấy phép mở MIT & Apache-2.0. Danh sách ứng dụng, biểu tượng và lịch sử hoàn tác đều nằm trên máy tính của bạn.',
    specs: [
      { value: 'Nhẹ & nhanh', label: 'Xây dựng bằng Rust & Tauri' },
      { value: '100% Cục bộ', label: 'Không cần mạng hay tài khoản' },
      { value: 'Mã nguồn mở', label: 'Công khai theo MIT & Apache-2.0' },
      { value: 'Không Root', label: 'Chỉ dùng kết nối chuẩn Android' },
    ],
    benchmarkNote:
      'Tối ưu tốc độ: mở nhanh, tìm kiếm tức thì và cuộn mượt kể cả khi điện thoại có hàng trăm ứng dụng.',
    networkTitle: 'Kết nối Internet (Không theo dõi)',
    networkBadge: '100% Cục bộ',
    networkItems: [
      {
        title: 'Không theo dõi, không quảng cáo, không cần tài khoản',
        detail: 'AppDock không bao giờ gửi mã thiết bị, danh sách ứng dụng hay thói quen sử dụng ra ngoài.',
      },
      {
        title: 'Kiểm tra bản cập nhật mới từ GitHub (tùy chọn)',
        detail: 'Chỉ kiểm tra xem có phiên bản mới hay không. Không tự tải hay tự cài đặt.',
      },
      {
        title: 'Tải thêm danh sách cộng đồng (UAD-NG) khi bạn chọn',
        detail: 'Chỉ tải về khi bạn chủ động bật và đồng ý trong mục Cài đặt.',
      },
    ],
    links: {
      repo: 'Mã nguồn trên GitHub',
      contributing: 'Hướng dẫn đóng góp',
      security: 'Chính sách bảo mật',
      license: 'Giấy phép MIT / Apache-2.0',
    },
  },
  download: {
    eyebrow: 'Tải về',
    heading: 'Tải AppDock cho Windows.',
    subheading:
      'Lấy trực tiếp từ trang phát hành chính thức trên GitHub. Bạn có thể kiểm tra mã SHA-256 trước khi chạy.',
    portableTitle: 'Windows Portable (ZIP)',
    portableDesc: 'Giải nén và mở AppDock dùng ngay — không cần cài đặt hay quyền quản trị.',
    installerTitle: 'Bộ cài Windows (.msi / .exe)',
    installerDesc: 'Bộ cài đặt chuẩn dự kiến bổ sung ở các phiên bản sau.',
    comingSoonBadge: 'Sắp ra mắt',
    downloadZipCta: 'Tải bản Portable ZIP',
    viewReleasesCta: 'Mở GitHub Releases',
    buildSourceTitle: 'Tự biên dịch từ mã nguồn',
    buildSourceDesc: 'Dành cho lập trình viên muốn tự build (cần Rust 1.89+ và Node.js 20+).',
    versionLabel: 'Phiên bản',
    releaseDateLabel: 'Ngày phát hành',
    fileSizeLabel: 'Dung lượng',
    checksumLabel: 'Mã kiểm tra toàn vẹn (SHA-256)',
    copyChecksum: 'Chép SHA-256',
    copiedChecksum: 'Đã chép',
    releaseNotesTitle: 'Điểm mới trong bản này',
    releaseHighlights: [
      'Giao diện gọn gàng hỗ trợ Chế độ Sáng, Tối, Hệ thống và song ngữ Việt / Anh.',
      'Danh mục Nên dọn chọn lọc kỹ, luôn có bước Xem lại thay đổi và Khôi phục nhanh.',
      'Bắt ứng dụng gây quảng cáo nổi, theo dõi RAM, bật Private DNS một bấm và ghép đôi Wi-Fi Android 11+.',
      'Kéo thả cài đặt tệp APK và gói nhiều phần kèm kiểm tra an toàn.',
    ],
    requirementsTitle: 'Yêu cầu hệ thống',
    requirements: [
      'Windows 10 hoặc 11 (64-bit)',
      'WebView2 (có sẵn trên Windows 11)',
      'Công cụ kết nối Android (ADB / Platform Tools)',
      'Android 8.0+ bật Gỡ lỗi USB (hoặc Android 11+ để dùng Wi-Fi)',
    ],
    preReleaseNotice:
      'Chưa có gói tải sẵn trên GitHub Releases. Mở trang GitHub Releases hoặc tự build bản v1.0.0 bên dưới.',
    otherPlatformsNote:
      'Hiện chưa có bản tải sẵn cho macOS và Linux — người dùng nâng cao có thể tự biên dịch từ mã nguồn.',
  },
  faq: {
    eyebrow: 'FAQ',
    heading: 'Câu hỏi thường gặp.',
    items: [
      {
        q: 'AppDock là gì?',
        a: 'Phần mềm miễn phí, mã nguồn mở cho Windows giúp quản lý ứng dụng Android, dọn ứng dụng rác an toàn, tìm app bật quảng cáo nổi và cài/xuất tệp APK.',
      },
      {
        q: 'Có cần root máy không?',
        a: 'Không. AppDock chỉ dùng kết nối USB/Wi-Fi chuẩn có sẵn của Android (ADB), không root và không mở khóa hệ thống.',
      },
      {
        q: 'Có cần bật Gỡ lỗi USB không?',
        a: 'Có. Bạn cần bật Tùy chọn nhà phát triển và Gỡ lỗi USB (hoặc Gỡ lỗi không dây trên Android 11+) rồi nhấn Cho phép khi điện thoại hỏi xác nhận.',
      },
      {
        q: 'Có kết nối qua Wi-Fi được không?',
        a: 'Có. Máy Android 11 trở lên có thể ghép đôi bằng mã 6 số và dùng qua Wi-Fi trong nhà không cần cáp USB.',
      },
      {
        q: 'Dọn ứng dụng có làm hỏng điện thoại không?',
        a: 'Gỡ nhầm app hệ thống quan trọng có thể gây lỗi. AppDock khóa sẵn thành phần cốt lõi, bảo vệ màn hình chính và bàn phím đang dùng, mặc định chọn Tắt (bật lại được) ở Chế độ An toàn và luôn cho xem trước trước khi áp dụng.',
      },
      {
        q: 'Có khôi phục được app đã gỡ không?',
        a: 'Ứng dụng hệ thống đã tắt hoặc gỡ có thể bật lại bất cứ lúc nào trong Khôi phục & Hoàn tác (Ctrl+H). Ứng dụng bạn tự cài sau khi gỡ sẽ xóa vĩnh viễn dữ liệu bên trong.',
      },
      {
        q: 'Dữ liệu được xử lý ở đâu?',
        a: 'Hoàn toàn trên máy tính của bạn. Danh sách app, biểu tượng và lịch sử hoàn tác nằm trên máy tính, không gửi dữ liệu theo dõi ra ngoài.',
      },
      {
        q: 'Hỗ trợ phiên bản Android nào?',
        a: 'Quản lý app cơ bản chạy trên Android 8.0 trở lên (đã kiểm thử trên OPPO, Samsung, Xiaomi, Pixel). Ghép đôi Wi-Fi cần Android 11+; xóa riêng bộ nhớ tạm cần Android 13+.',
      },
      {
        q: 'AppDock có miễn phí không?',
        a: 'Có — hoàn toàn miễn phí và mã nguồn mở theo giấy phép MIT & Apache-2.0, không quảng cáo và không cần tài khoản.',
      },
    ],
  },
  footer: {
    tagline: 'Phần mềm miễn phí, mã nguồn mở giúp quản lý ứng dụng và dọn rác Android trên Windows.',
    productHeading: 'Sản phẩm',
    resourcesHeading: 'Tài nguyên',
    legalHeading: 'Pháp lý',
    links: {
      features: 'Tính năng',
      safety: 'An toàn',
      download: 'Tải về',
      docs: 'Tài liệu',
      changelog: 'Changelog',
      releases: 'GitHub Releases',
      github: 'GitHub',
      license: 'MIT / Apache-2.0',
      privacy: 'Chính sách bảo mật',
      contributing: 'Đóng góp',
    },
    copyright: '© phohoccode · MIT & Apache-2.0',
    footerBadge: 'Chạy cục bộ · Không theo dõi · Mã nguồn mở',
  },
  pwa: {
    installButton: 'Cài web app',
    installTitle: 'Cài trang web AppDock để xem nhanh tài liệu và changelog khi ngoại tuyến',
    updateAvailable: 'Đã có phiên bản mới của trang web.',
    updateReload: 'Tải lại',
    updateDismiss: 'Đóng thông báo cập nhật',
    offlineBadge: 'Chế độ ngoại tuyến',
    offlineHeading: 'Bạn đang không có kết nối mạng.',
    offlineDescription:
      'Trang này chưa được lưu sẵn hoặc cần mạng để tải. Bạn vẫn có thể mở trang chủ, tài liệu hướng dẫn và changelog đã được lưu ngoại tuyến.',
    offlineRetry: 'Thử lại',
    offlineHome: 'Trang chủ',
    offlineCachedTitle: 'Đọc được khi ngoại tuyến',
    offlineHomeDesc: 'Tổng quan sản phẩm & cơ chế an toàn',
    offlineDocsDesc: 'Hướng dẫn USB/Wi-Fi ADB và lệnh CLI',
    offlineChangelogDesc: 'Lịch sử phiên bản & ghi chú phát hành',
  },
};
