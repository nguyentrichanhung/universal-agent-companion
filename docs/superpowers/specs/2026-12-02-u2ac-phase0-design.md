# U2AC — Thiết kế Phase 0 (kiểm chứng kỹ thuật, Linux + macOS)

- Ngày: 2026-12-02
- Trạng thái: DRAFT — chờ người dùng duyệt
- Nguồn yêu cầu: `U2AC_Agent_Implementation_Plan_v0.1.md` (gọi tắt "Plan"), `character-pack/`
- Phạm vi tài liệu này: Phase 0 → cổng G0. P1–P4 chỉ bắt đầu sau khi G0 được duyệt.

## 1. Mục đích và lý do

Xây Universal 2D Agent Companion: app desktop nhẹ, chạy cục bộ, hiện một nhân vật 2D trong suốt trên màn hình và đổi tư thế theo hoạt động quan sát được của Codex và Claude Code chạy cục bộ. Nhân vật mặc định là bộ "U2AC Rose Chibi" trong `character-pack/`.

Phase 0 tồn tại vì Plan yêu cầu kiểm chứng các giả định rủi ro (overlay trong suốt, hook của provider, fail-open) bằng bằng chứng thật trước khi viết code production. Kết quả của Phase 0 là bằng chứng + hợp đồng + ADR để người dùng duyệt G0, không phải tính năng.

## 2. Mục tiêu, không-mục tiêu, phản-mục tiêu

**Mục tiêu (G0, theo Plan §9 và §13):**
1. Spike overlay Tauri 2 chạy được trên **cả Linux và macOS**: ảnh nhân vật trong suốt, kéo thả, click-through, cơ chế khôi phục qua tray.
2. Fixture vòng đời thật (đã làm sạch) từ một phiên Codex CLI và một phiên Claude Code CLI.
3. Hook bridge tối thiểu gửi sự kiện chuẩn hoá qua Unix socket, fail-open; đo độ trễ hook và xác nhận agent vẫn chạy bình thường khi companion tắt/socket không tồn tại.
4. Replay fixture qua bridge → spike hiển thị ít nhất `idle`, `processing`, `working`, end-of-turn.
5. Bản nháp hợp đồng: `agent-event.v1`, `character-pack.v1`, bảng chuyển trạng thái.
6. ADR-001…005, audit upstream, ma trận năng lực provider, `TASKS.md`, risk register.
7. Review kiến trúc độc lập (R1) nếu thực sự có reviewer; nếu không thì ghi rõ là chưa có.

**Không-mục tiêu trong Phase 0:** code production, cấu trúc repo cuối cùng, installer hoàn chỉnh, multi-character, remote relay, MCP, đóng gói/notarize, art mới.

**Phản-mục tiêu (thất bại dù "chạy được"):**
- Báo cáo kết quả test không thực sự chạy, hoặc coi replay mock là tích hợp thật.
- Hook làm chậm/chặn/đổi hành vi agent, hoặc sửa cài đặt hook/approval toàn cục của người dùng mà không được phép.
- Fixture/log chứa prompt, code, đường dẫn đầy đủ, token.
- Coi `completed` là "code đúng", hoặc giả lập approval/success.

## 3. Ràng buộc và thực trạng đã kiểm

| Hạng mục | Thực trạng (verified 2026-12-02) |
|---|---|
| Máy phát triển | Ubuntu 22.04.5 x86_64, GNOME Shell trên Xorg (`DISPLAY=:0`, có compositor mutter); cũng có một Xvfb |
| macOS | Người dùng có máy Mac để kiểm tra; agent không có truy cập trực tiếp (chưa có SSH) |
| Toolchain | Rust/Cargo 1.99.1, Node 26.13, `libwebkit2gtk-4.1-dev` 2.50.4, `libgtk-3-dev`; `cargo-tauri` chưa cài |
| Codex | `codex-cli 0.172.0`; feature `hooks` = stable/true; có cơ chế **hook trust** (cờ `--dangerously-bypass-hook-trust`); `~/.codex/config.toml` đã có hook state của plugin ecc/ponytail |
| Claude Code | `2.1.333`; `~/.claude/settings.json` hiện không có khối `hooks` (hook có thể đến từ plugin) |
| Desktop app của provider | Codex Desktop / Claude Desktop không có bản Linux → chỉ kiểm được trên Mac hoặc đánh dấu `untested` |
| Repo | Bản clone upstream `dsh-whale-musume` v2.5.3 tại `e4f82a1a0e0fd5121b388d6851b4c6ddbdc2120c`; `origin` = repo U2AC của người dùng; Plan + `character-pack/` chưa commit |
| Character pack | 92 pose WebP 512×512 (+PNG), manifest `u2ac-character-pack-draft/1`, 27 state theo tên upstream, `tool_overrides` theo từ khoá; có `styles/character.css` (CSS upstream nguyên bản, cần DOM `data-dsh-whale-*`), `validation-report.md`, `reports/` (gồm `generation-log.json`), `reference/` (ảnh tham chiếu của người dùng); giấy phép art chưa rõ |
| Remote `origin` | Repo **PUBLIC** trên GitHub |

Ràng buộc khác: báo cáo bằng tiếng Việt, code/schema/identifier bằng tiếng Anh; không hiển thị SHA/ID kỹ thuật trong UI (sở thích người dùng); artefact tạm của tác vụ nền đặt trong `/tmp`.

## 4. Các phương án đã cân nhắc

| Phương án | Đánh đổi | Kết luận |
|---|---|---|
| **A. Tauri 2** (Rust + TS, WebKitGTK trên Linux, WKWebView trên Mac) | Nhẹ, khớp kiến trúc Plan; rủi ro: trong suốt trên Linux phụ thuộc compositor, Mac cần `macOSPrivateApi` (không App Store) | **Người dùng chọn** |
| B. Electron | Overlay/click-through ổn định nhất; RAM lớn, khó đạt < 150 MB | Phương án dự phòng; chỉ chuyển qua ADR nếu spike A thất bại yêu cầu cứng |
| C. Native riêng (Swift/AppKit + GTK) | Hai codebase, đi ngược mục tiêu song song | Loại |

## 5. Quyết định đã chốt với người dùng

- Xây song song Linux và macOS; Mac được kiểm bởi người dùng.
- Framework: Tauri 2 (phương án A).
- Làm đúng Plan: Phase 0 trước, dừng ở G0 chờ duyệt.
- **Git:** làm trên nhánh local, chưa push lên `origin` (public). Khi commit pack, loại `character-pack/reference/` và `character-pack/reports/generation-log.json` (qua `.gitignore`).
- **Mac:** MacBook Apple Silicon. Bản Mac được build bằng GitHub Actions runner macOS (arm64) thành `.app` chưa ký để người dùng tải về. Vì chưa push lên `origin`, chạy workflow cần push nhánh spike: chỉ push code spike + workflow, không push ảnh pack; artefact build dùng một ảnh placeholder hoặc người dùng trỏ app tới thư mục pack có sẵn trên máy Mac (quyết định của agent, xem §6.2).
- **Linux `:0`:** agent được phép mở cửa sổ và giả lập input trên phiên GNOME Xorg thật.
- **Thu fixture:** agent tự chạy phiên không tương tác (dùng quota người dùng, tác vụ nhỏ); người dùng chạy một phiên tương tác ~5 phút theo kịch bản agent soạn để thu approval và interrupt.
- **Desktop app trên Mac:** Codex Desktop và Claude Desktop — đưa vào checklist Mac.

## 6. Thiết kế Phase 0

### 6.1 Bố cục trong repo (Phase 0)

Phase 0 **không** tái cấu trúc repo. Code upstream giữ nguyên làm đối tượng audit. Thêm mới:

```text
docs/
  adr/ADR-001-framework.md … ADR-005-character-format.md
  architecture/ARCHITECTURE.md          # trạng thái: PROPOSED
  validation/UPSTREAM_AUDIT.md
  validation/TECHNICAL_VALIDATION.md
  validation/MAC_CHECKLIST.md
  integration/PROVIDER_CAPABILITIES.md
schemas/agent-event.v1.schema.json
schemas/character-pack.v1.schema.json
fixtures/codex/*.jsonl, fixtures/claude/*.jsonl   # chỉ bản đã làm sạch
spikes/overlay/        # Tauri 2 app tối thiểu (throwaway)
spikes/hook-bridge/    # bridge tối thiểu + capture/sanitize + replay
TASKS.md
```

`spikes/` là code bỏ đi, không phải production. Tái cấu trúc sang layout Plan §7 (và gỡ code upstream khỏi working tree, giữ trong git history) là việc đầu tiên của P1 sau khi G0 duyệt.

### 6.2 Spike overlay (A1)

Một Tauri 2 app: cửa sổ trong suốt, không viền, always-on-top tuỳ chọn, hiện một pose từ `character-pack/`, hiệu ứng `breathe-soft` lấy từ `calibration/animation-contract.json`.

Cần chứng minh trên **mỗi** OS, ghi vào `TECHNICAL_VALIDATION.md` (OS, phiên bản, phần cứng, Tauri version, quan sát thực tế):
- nền trong suốt thật (không khung đen/trắng), alpha mép ảnh sạch;
- kéo thả; bật/tắt click-through; **khôi phục click-through qua tray/menu bar** khi overlay không nhận chuột;
- không cướp focus khi hiện/đổi pose (nơi nền tảng hỗ trợ);
- scale HiDPI/Retina; nhiều màn hình nếu có;
- macOS: Spaces/fullscreen; ghi rõ hệ quả của `macOSPrivateApi` với ký/phân phối;
- Linux: chạy trên phiên GNOME Xorg thật (`:0`); Wayland ghi `untested` nếu không có phiên Wayland.

**Yêu cầu cứng (quyết định của agent):** nền trong suốt thật, kéo thả, click-through + khôi phục qua tray, hiển thị đúng HiDPI. Các mục còn lại (focus, nhiều màn hình, Spaces/fullscreen, Wayland) không đạt thì ghi là giới hạn đã biết. Nếu một yêu cầu cứng không đạt trên bất kỳ OS nào: dừng, ghi ADR-001 kèm so sánh Electron cho OS đó, chờ người dùng quyết; không tự đổi stack.

Linux: agent tự chạy và tự kiểm trên `:0` (được phép giả lập input, ví dụ `xdotool`). macOS: workflow `.github/workflows/spike-macos.yml` build `.app` arm64 chưa ký trên GitHub Actions; app nhận đường dẫn thư mục pack qua biến môi trường/tham số nên ảnh pack không cần nằm trên GitHub (người dùng copy `character-pack/` sang Mac). Checklist ghi cách mở app chưa ký (`xattr -dr com.apple.quarantine`). Agent cung cấp `MAC_CHECKLIST.md` với từng bước + ô ghi kết quả; người dùng chạy và gửi lại kết quả/ảnh chụp. Không có kết quả Mac thì mục đó là `unknown`, G0 chưa đóng.

### 6.3 Hook và fixture (A2)

- Đọc tài liệu chính thức hiện hành của Codex hooks và Claude Code hooks; ghi URL, ngày truy cập, tên hook, schema payload, matcher, vị trí cấu hình, exit/output semantics.
- **Cô lập cài đặt:** Phase 0 không sửa cấu hình hook toàn cục của người dùng (`~/.codex`, `~/.claude`). Hook được cài ở phạm vi project trong một thư mục scratch (Claude: `.claude/settings.json` của project; Codex: phạm vi project nếu tài liệu hỗ trợ, nếu không thì ghi `unknown`). **Không** sao chép `auth.json` hay credential sang `CODEX_HOME` tạm (quyết định của agent). Hook toàn cục sẵn có của người dùng (ecc/ponytail, plugin Claude) vẫn chạy trong phiên scratch: chấp nhận, ghi là nhiễu trong báo cáo; độ trễ của bridge được đo riêng bằng cách gọi trực tiếp binary, độ trễ end-to-end chỉ là tham khảo. Nếu Codex hook trust bắt buộc cần thao tác của người dùng, dừng và hỏi; không dùng `--dangerously-bypass-hook-trust` mặc định.
- Phiên thu fixture: tác vụ tổng hợp nhỏ trong thư mục scratch (đọc file, sửa file, chạy lệnh, chạy test, gặp lỗi), không đụng công việc thật của người dùng.
- Capture thô chỉ nằm trong `/tmp/u2ac-p0/`, không commit. Sanitizer theo allowlist (provider id, tên hook/sự kiện, tool category, timestamp, id tương quan đã băm/đánh lại); bỏ prompt, tham số tool, output, cwd/đường dẫn.
- Mỗi sự kiện provider được ánh xạ sang từ vựng chuẩn Plan §5.1; sự kiện không có thì ghi capability flag = false và degrade, không bịa.
- Hook bridge: một binary nhỏ (Rust) đọc stdin của hook, chuẩn hoá, gửi tới Unix socket của user với timeout cứng; luôn trả exit/output trung tính theo semantics của provider; socket không tồn tại → thoát ngay thành công. Đo p50/p95 độ trễ hook với companion bật và tắt.
- Phiên tương tác do người dùng chạy (~5 phút, trên máy Linux này): kịch bản gồm một lần từ chối/duyệt quyền và một lần ngắt giữa chừng (Esc/Ctrl-C), cho cả Codex và Claude Code.
- Desktop app của provider (Codex Desktop, Claude Desktop trên Mac): trước hết xác định từ tài liệu chính thức app có đọc hook không và đọc ở đâu. Nếu cần cấu hình toàn cục trên Mac, checklist kèm bước sao lưu, cài và gỡ/khôi phục, người dùng tự thực hiện. Không kiểm được thì ghi `untested`.

### 6.4 Replay và trạng thái (A4 tối thiểu)

Replay `fixtures/*.jsonl` qua socket vào spike; reducer tối thiểu trong spike map sự kiện → state trình bày. Chứng minh `idle`, `processing`, `working`, end-of-turn. `waiting` (approval) và `error` chỉ đánh dấu supported khi có fixture thật chứng minh. Reducer này là throwaway; bảng chuyển trạng thái chính thức là sản phẩm tài liệu (ADR-003).

### 6.5 Character pack (A3)

- Viết `character-pack.v1.schema.json` theo Plan §5.4, chấp nhận canvas 512 (Plan chỉ *khuyến nghị* 768/1024).
- Không sửa ảnh trong `character-pack/`. Bổ sung ánh xạ state chuẩn của Plan → pose có sẵn (đề xuất ban đầu, xem §7). Phần `tool_overrides` dựa trên từ khoá của upstream bị thay bằng `tool_category` từ adapter (Plan cấm phân loại bằng nội dung lệnh).
- Dùng `styles/character.css` và `calibration/animation-contract.json` làm nguồn cho `breathe-soft` và các animation khác; CSS cần adapter vì selector `data-dsh-whale-*`.
- Ghi các lệch so với Plan: state theo tên upstream, filename còn tiền tố `dsh-whale-`, giấy phép art chưa rõ.

### 6.6 Audit upstream và review

- `UPSTREAM_AUDIT.md`: SHA `e4f82a1…`, license MIT, ma trận tái dùng theo file/symbol thật (`assets/whale-moe-core.js`, `assets/dsh-whale-moe.js`, `assets/dsh-whale-moe.css`, `lib/`, scripts, tests).
- R1: review độc lập bởi một agent/model khác nếu có sẵn; ghi đúng ai đã review. Không có thì ghi "chưa review độc lập".

## 7. Ánh xạ state → pose đề xuất (quyết định của agent, người dùng sửa được)

| State Plan | Pose | Ghi chú |
|---|---|---|
| idle | idle-cute | fallback |
| greet | greet | |
| processing | thinking | |
| planning | work-idea | |
| working | running | |
| coding | work-meeting | giữ ánh xạ "write" của upstream |
| reading | curious | |
| searching | work-idea | trùng planning, chấp nhận ở P0 |
| terminal | work-slack-phone | theo upstream "bash" |
| testing | work-review | |
| waiting (approval) | waiting | |
| completed | success | ngắn hạn, chỉ khi quan sát kết thúc bình thường |
| error | failure | |
| interrupted | meme-doubt | cần phân biệt với error |
| sleeping | sleep | |
| multi_agent | work-boss | |
| unknown | abstract | |
| disconnected | afk | |

## 8. Phần để lại cho người xây dựng

- Chọn crate/thư viện cụ thể (Tauri plugin tray, serde, JSON Schema validator), định dạng file ADR, chi tiết sanitizer.
- Ngưỡng timeout hook cụ thể (đề xuất ≤ 200 ms, đo rồi chốt trong ADR-004).
- Nội dung chi tiết `TASKS.md` cho P1–P4 và risk register.

## 9. Điều kiện hoàn tất Phase 0

Đủ các mục §2 với bằng chứng thật, kết quả Mac từ người dùng, và người dùng duyệt G0. Mục nào không kiểm được thì ghi `unknown/untested` kèm lý do và quyền truy cập còn thiếu; khi đó G0 không tự coi là đạt.
