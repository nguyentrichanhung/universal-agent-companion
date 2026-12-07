# ADR-003 — Reducer có thẩm quyền

**Trạng thái: ACCEPTED** — người dùng duyệt baseline tại G0, 2026-12-03. Các ý `proposed` trong thân ADR là phạm vi P1 trở đi.

Xem [ADR-008](ADR-008-optional-extended-features.md) cho ngữ cảnh gợi ý tùy chọn và thời tiết. Rust vẫn có thẩm quyền; không thêm reducer vòng đời ở WebView.

## Bối cảnh và quyết định đề xuất

`proposed`: Rust giữ vòng đời, dữ liệu tương quan, thời điểm quan sát và kết nối; TypeScript chỉ chọn pose, chạy animation và tương tác ngắn hạn, không cài reducer thứ hai. Không để hover/click che duyệt hoặc lỗi. Dùng fixture chung để kiểm hợp đồng IPC.

## Bảng chuyển trạng thái

`verified`: Hàng mô tả [reduce.rs](../../spikes/protocol/src/reduce.rs) dùng khóa `(provider, session_id)`; mọi sự kiện trừ `session.ended` tạo phiên nếu thiếu và cập nhật thời điểm quan sát. Cột chuyển đổi ghi phần thay đổi; trạng thái hiển thị áp theo thứ tự ưu tiên bên dưới.

| Tín hiệu | Chuyển đổi | Nhãn |
|---|---|---|
| Chưa có phiên / `session.started` | Không đặt trạng thái bận; phiên mới hiện `idle`; không reset phiên hiện có | `verified` |
| `session.ended` | Xóa riêng phiên; nếu không còn phiên thì `idle` | `verified` |
| `turn.started` | Xóa tool, approval và phản hồi cũ; bật lượt, hiện `processing` nếu không có ưu tiên cao hơn | `verified` |
| `tool.started` | Có ID: thay bản ghi cùng ID và đưa tool lên cuối; thiếu ID: không ghi tool; category thiếu dùng `other` | `verified` |
| `tool.completed` / `tool.failed` | Giữ approval `__unattributed__` đến ranh giới lượt/phiên; có ID thì bỏ đúng tool và approval cùng ID; failure đặt `error` thoáng qua. Không tắt cờ lượt | `verified` |
| `approval.requested` | Ghi theo ID rõ ràng, nếu thiếu thì theo tool duy nhất phù hợp category nếu có, nếu không thì `__unattributed__`; suy ra không phải tương quan được provider xác nhận | `verified` |
| `approval.resolved` | Chỉ bỏ approval đúng ID; thiếu ID không đổi. Không có hook thật phát sự kiện này trong dữ liệu đã kiểm | `verified` |
| `turn.completed` / `turn.failed` / `turn.interrupted` | Tắt lượt, xóa tool, approval và phản hồi cũ; đặt lần lượt `completed` / `error` / `interrupted` | `verified` |
| `subagent.started` / `subagent.ended` | Parse được, chỉ cập nhật lần quan sát; không đổi vòng đời ở spike | `verified` |
| `model.processing`, `agent.disconnected` / `agent.reconnected` | Không thuộc enum/schema v1, spike không parse | `proposed` P1 |
| Hết hạn phản hồi | `error` sau 3 giây, `interrupted` và `completed` sau 2 giây; tính lại ưu tiên, không làm kết thúc lượt | `verified` |
| 10 phút không sự kiện / dữ liệu thiếu hoặc mâu thuẫn không đối soát được | `unknown`, không tính stale như đang bận hoặc đã hoàn tất | `proposed` P1 |
| Listener mất kết nối | `disconnected`; khi khôi phục, chỉ dựng lại từ bằng chứng hợp lệ, nếu thiếu thì `unknown` | `proposed` P1 |
| Khởi động lại / sự kiện trùng, sai thứ tự | Không khôi phục thành công giả; dedup trước reducer, đối chiếu turn/tool và sequence nếu có, không cho sự kiện cũ xóa trạng thái đã biết của lượt mới | `proposed` P1 |
| Nhiều subagent / biến thể giao diện | Theo dõi child riêng khi có tương quan; `greet`, `planning`, `sleeping` không do spike suy từ hook | `proposed` P1; giới hạn spike `verified` |

`verified`: Ưu tiên spike: `waiting` > `error` > tool gần nhất > `processing` > `interrupted` > `completed` > `idle`. Tool `read`/`code_edit`/`search`/`shell`/`test`/`subagent` lần lượt hiện `reading`/`coding`/`searching`/`terminal`/`testing`/`multi_agent`; `mcp` và `other` hiện `working`. Cùng ưu tiên thì chọn quan sát gần hơn; hòa tuyệt đối chưa có tie-break tường minh. `completed` chỉ là kết thúc lượt bình thường, không phải xác nhận chất lượng.

## Phương án khác, bằng chứng và rủi ro

`proposed`: Bác reducer Rust và TS chạy song song vì dễ lệch nghĩa. Giữ thứ tự ưu tiên, tách stale/disconnected khỏi các phiên đang hoạt động; ưu tiên phiên được chọn khi chọn phiên theo giao diện, còn tổng hợp dùng recency và khóa phiên làm tie-break ổn định. Thêm test fixture về parallel/nested, trùng/sai thứ tự, restart, stale và reconnect.

`verified`: [Test reducer](../../spikes/protocol/tests/reduce.rs) và [kết quả tương tác](../integration/PROVIDER_CAPABILITIES.md): Không thấy sự kiện từ hook Claude đã đăng ký khi từ chối trong hộp thoại thủ công, nên lượt mới dọn trạng thái treo; Codex daemon có thể thiếu `session.ended`. Khi không xác định được một tool phù hợp, spike giữ pending chưa quy kết; gộp nhiều approval thiếu ID có thể mất phân biệt (`verified` theo cấu trúc set trong spike).
