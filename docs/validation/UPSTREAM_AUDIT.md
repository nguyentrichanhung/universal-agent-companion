# Audit upstream và ma trận tái sử dụng

Ngày: 2026-12-02. Phạm vi: snapshot `dsh-whale-musume` version **2.5.3**, upstream commit `e4f82a1a0e0fd5121b388d6851b4c6ddbdc2120c`. **Verified:** commit này là ancestor của worktree; các đường dẫn mã, test, script, license và manifest được xét không có diff so với commit đó. Các nhãn dưới đây phân biệt bằng chứng với đề xuất; ma trận là đầu vào cho ADR-003/005, không phải quyết định triển khai cuối cùng.

## License và xuất xứ

- **Verified:** `LICENSE` là MIT, copyright 2026 Sutera-Diffusus; `package.json` khai báo MIT. Khi phân phối bản sao hoặc phần đáng kể của mã cần giữ thông báo copyright và license theo điều kiện MIT.
- **Verified về nguồn theo character-pack README:** U2AC Rose Chibi được tạo bằng công cụ image generation tích hợp dựa trên ảnh tham chiếu do người dùng cung cấp, không tái sử dụng tranh cá voi upstream. `character-pack/repository-audit.md` ghi mapping và giới hạn kiểm chứng; `character-pack/compatibility/UPSTREAM-LICENSE` là license của CSS/snapshot mã upstream, không chứng minh quyền với art mới.
- **Unknown:** license/quyền phân phối art Rose Chibi chưa rõ. Không suy ra art là MIT từ license mã; không phân phối art khi chưa xác nhận quyền. Pack ở ngoài worktree và chỉ được đọc, không đưa ảnh hoặc ảnh tham chiếu vào audit.

## Ma trận

Nhãn `reuse / adapt / replace` là **proposed**, vai trò là **verified** từ mã tại path và symbol tương ứng.

| Path | Symbol | Vai trò | reuse / adapt / replace | Lý do |
|---|---|---|---|---|
| `assets/whale-moe-core.js` | `computeState` | Tính state từ signals, trạng thái trước và thời gian | adapt | Logic thuần hữu ích nhưng ưu tiên và tín hiệu phải khớp event adapter và bảng state U2AC; không coi kết thúc là bằng chứng code đúng. |
| `assets/whale-moe-core.js` | `POSES` | Mapping state sang pose upstream | adapt | Đọc mapping từ character pack, không cố định danh tính hay bộ state cũ. |
| `assets/whale-moe-core.js` | `resolveFloatSize` | Tính kích thước float | adapt | Kiểm lại scale, màn hình và ràng buộc overlay desktop. |
| `assets/whale-moe-core.js` | `classifyTask` | Phân loại từ text | replace | Dùng `tool_category` do provider adapter cung cấp, không phân loại theo nội dung lệnh. |
| `assets/dsh-whale-moe.js` | `detectToolPose` | Tìm node tool trong DOM host và chọn pose | replace | Không quan sát DOM DeepSeek Harness; nhận sự kiện chuẩn hoá từ Agent Adapter. |
| `assets/dsh-whale-moe.js` | `TOOL_POSES` | Bảng keyword → pose | replace | Mapping theo category có cấu trúc thay vì quét keyword/nội dung. |
| `assets/dsh-whale-moe.js` | `MutationObserver` | Quan sát thay đổi DOM host | replace | Hook event qua adapter thay cho tín hiệu suy ra từ DOM. |
| `assets/dsh-whale-moe.js` | `setPose` | Đổi lớp ảnh và animation chuyển pose | adapt | Cần renderer desktop, xử lý load/race và reduced motion; CSS riêng không đủ. |
| `assets/dsh-whale-moe.js` | `statePose` | Chọn pose theo state/view | adapt | Tách lựa chọn pose khỏi host và dùng manifest của pack. |
| `assets/dsh-whale-moe.js` | `peekSize` | Tính kích thước peek từ calibration | adapt | Calibration phụ thuộc ảnh; chỉ dùng nếu layout tương ứng còn cần. |
| `assets/dsh-whale-moe.js` | `resolveLayout` | Đặt mascot theo layout host | replace | Geometry composer/sidebar của host không phải cửa sổ desktop. |
| `assets/dsh-whale-moe.js` | `preloadCore` | Nạp trước các pose lõi | adapt | Tổng quát hoá danh sách theo pack, không giả định tên file upstream. |
| `assets/dsh-whale-moe.css` | `wm-breathe-soft` | Keyframe thở | reuse | Có thể dùng lại hiệu ứng theo MIT, giữ attribution và kiểm tra cascade/reduced motion. |
| `assets/dsh-whale-moe.css` | `data-dsh-whale-frame` | Selector frame của host | adapt | Cần adapter DOM hoặc port selector sang renderer U2AC; không giả định CSS tự vận hành. |
| `lib/index.js` | `apply` | Đăng ký route tài nguyên qua host | replace | Tauri phục vụ tài nguyên theo cơ chế riêng, không phụ thuộc webServer host. |
| `lib/client.js` | `boot` | Nạp và chèn CSS/JS vào client host | replace | Bootstrap renderer desktop thay cho injection client DeepSeek Harness. |
| `lib/client.js` | `injectStyle` | Chèn stylesheet vào DOM | replace | Không ghép trực tiếp vào DOM của host. |
| `scripts/build-assets.py` | `trim` | Cắt theo alpha threshold | adapt | Tham khảo pipeline ảnh khi cần; không chạy hoặc sửa ảnh pack trong audit. |
| `scripts/build-assets.py` | `fit` | Fit ảnh vào canvas | adapt | Tham số phụ thuộc artwork và calibration riêng; script không tái tạo toàn bộ pack. |
| `assets/peek-calibration.json` | `home-peek` | Bounding box và padding của ảnh peek upstream | replace | Số đo phụ thuộc art gốc; dùng calibration đo trên art mới. |
| `test/whale-moe-core.test.mjs` | `priority: error beats tool and thinking` | Test ưu tiên state | adapt | Viết test cho semantics event U2AC, không coi test upstream chứng minh tích hợp desktop. |
| `cordis.patch.yml` | `insert` | Patch đăng ký plugin vào bundle Cordis | replace | Tích hợp bằng app và Agent Adapter, không patch bundle host. |

## Coupling và giới hạn

**Verified:** renderer dùng `data-dsh-whale-*` và DOM host, bao gồm observer và truy vấn tool; bootstrap/client và patch Cordis phụ thuộc cơ chế plugin DeepSeek Harness. **Proposed:** thay tín hiệu host bằng adapter Codex/Claude Code, tách renderer desktop khỏi injection, và điều chỉnh CSS hoặc DOM tương thích. State, category và behavior phải được ADR-003/005 cùng kiểm thử thực tế xác nhận; không suy ra khả năng provider từ DOM upstream.

**Unknown:** chất lượng parity đồ họa, hiệu ứng trên desktop và tính tương thích end-to-end chưa được kiểm thử bởi audit này. Pack audit ghi thiếu tham chiếu preload một asset upstream; không coi danh sách preload là inventory hợp lệ. Không có kết luận quyền phân phối art chỉ từ nguồn gốc tạo ảnh.


**Cập nhật 2026-12-03:** người dùng tuyên bố art Rose Chibi do chính họ tạo bằng AI và thuộc quyền sở hữu của họ (tuyên bố của chủ sở hữu, không phải thẩm định pháp lý).
