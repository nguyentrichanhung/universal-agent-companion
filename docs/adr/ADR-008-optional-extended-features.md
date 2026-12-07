# ADR-008 — Tính năng mở rộng tùy chọn

**Trạng thái: ACCEPTED** — áp dụng cho bốn tính năng Rose mở rộng. Chỉ bổ
sung ngoại lệ dưới đây cho [ADR-002](ADR-002-event-interfaces.md),
[ADR-003](ADR-003-authoritative-reducer.md) và [ADR-005](ADR-005-character-format.md).
Mỗi tính năng có một công tắc, tắt mặc định; lần bật đầu tiên cần xác nhận
riêng, từ khay hoặc Sổ tay. Chọn gói, nhập tiến độ và chọn thành phố không
bật tính năng. Tắt trả lại hành vi cũ, không tắt sự kiện cơ bản.

## Nội dung xác nhận lần đầu

| Tính năng | Thông báo |
|---|---|
| Chủ đề prompt | Nội dung chỉ được xem trong bộ nhớ của tiến trình hook, không bao giờ được lưu, ghi log hay gửi đi. Khi tắt, nội dung không được phân loại. Khi bật, hook xét tối đa 4 KiB đầu của prompt và chỉ gửi mã chủ đề và từ khóa meme cho U2AC trên máy này. |
| Loại lệnh shell | Nội dung chỉ được xem trong bộ nhớ của tiến trình hook, không bao giờ được lưu, ghi log hay gửi đi. Khi tắt, nội dung không được phân loại. Khi bật, hook xét tối đa 1 KiB đầu của lệnh shell và chỉ gửi mã review, deploy hoặc debug cho U2AC trên máy này. |
| Thời tiết | Tên thành phố được gửi qua HTTPS cho Open-Meteo khi bạn tìm. Sau khi chọn, U2AC chỉ lưu tên và tọa độ làm tròn 2 chữ số. Khi Rose hiện, chỉ tọa độ được gửi để lấy thời tiết mỗi 30 phút. |
| Đọc thoại thành tiếng | Rose phát tệp MP3 có sẵn trong gói nhân vật. U2AC không gửi dữ liệu đi và không sinh giọng lúc chạy. |

## Phạm vi ngoại lệ

- **ADR-002 — dữ liệu tối thiểu.** Chỉ hook xét phần đầu nội dung của sự kiện
  bắt đầu lượt hoặc bắt đầu tool shell đủ điều kiện. Bộ phân loại là bảng
  quy tắc cục bộ, không gọi model/API. Không chuyển JSON nguồn, văn bản
  prompt hay lệnh đến app; không có bản sao ở log, lỗi, crash dump, IPC hay
  bộ lưu sau hook. Nếu không tắt được core dump thì bỏ phân loại. Chỉ thêm
  `topic`, tối đa ba `keywords`, hoặc `tool_kind` (enum), không thay
  `tool_category`. `features.json` chỉ chứa `schema_version: 1`,
  `prompt_topics` và `shell_kinds`; tệp `0600` trong thư mục socket `0700`.
  Thiếu/tệp không an toàn/cờ tắt thì không phân loại và gửi `1.1` như cũ;
  sự kiện có hint dùng `1.2`. App mới nhận `1.0`, `1.1`, `1.2`.
- **ADR-003 — reducer vẫn có thẩm quyền.** Rust kiểm phiên/lượt/tool,
  xóa hint đúng ranh giới và che hint đã xếp hàng khi tắt. WebView chỉ chọn
  cách hiển thị từ ngữ cảnh đã rút gọn. Từ khóa là cue một lần, không đọc
  lại từ snapshot; tiến độ chỉ giữ phần thưởng/bộ đếm đã rút gọn từ sự kiện
  hợp lệ, không lưu nội dung. Thời tiết do Rust quản lý: HTTPS, timeout 10 s,
  không cookie, user-agent `u2ac/<phiên bản>`. Không kết nối khi tắt, ngừng
  yêu cầu dự báo khi ẩn và bỏ kết quả đến muộn khi tắt/đổi thành phố; không
  mở `connect-src` cho WebView. Hiệu ứng thời tiết chỉ ở trong nhân vật,
  không phủ badge.
- **ADR-005 — gói vẫn là dữ liệu cục bộ.** Chỉ thêm map pose, điều kiện thoại
  và tham chiếu MP3 tùy chọn, giữ schema manifest/view `1.0`. Không có URL
  ngoài, script hay lệnh từ gói. Chỉ phát tệp đã kiểm trong snapshot của
  gói: tối đa 64 MiB/gói, MP3 mono 48 kb/s, 256 KiB/tệp và 28 MiB âm thanh;
  âm lượng mặc định 60%. Rose dùng **bản sao giọng chính OmniVoice đã được
  chủ dự án duyệt**, không phải giọng thiết kế. Chủ dự án chịu trách nhiệm
  về quyền phân phối giọng tham chiếu. Âm thanh tham chiếu và bản chép của
  nó không có trong Git; chỉ clip thoại đã tạo nằm trong gói nguồn Rose.
  Quy định về quyền ảnh ở ADR-005 không đổi.

## Quay về bản trước

App cũ trước Nhóm 4 nhận `1.1`, không nhận `1.2`. Tắt hai công tắc hook
trước khi thoát nếu có thể; nếu tệp cờ còn sót, xóa đúng `features.json`
của app đã thoát trong thư mục socket riêng. Việc thay app không thay cho
việc cài lại hook. Chạy lại `u2ac-setup install` **của bản cũ** theo
[ADR-007](ADR-007-single-character-notices.md) và [hướng dẫn cài đặt](../INSTALL.md).
Không tắt toàn bộ sự kiện để khắc phục một phiên bản không tương thích.
