# U2AC P2 — Tích hợp local qua plugin (thiết kế)

Ngày: 04/12/2026. Trạng thái: nháp, chờ chủ dự án duyệt.
Phạm vi: P2.1–P2.3 và gate G2 trong `TASKS.md`; Plan §5.2, §9 (P2), §10.

## 1. Mục đích

Sau P1, nhân vật đổi pose khi nhận sự kiện, nhưng hook chỉ được cài tay trong một thư mục thử. P2 làm cho Claude Code và Codex thật, ở mọi thư mục làm việc trên máy của người dùng, điều khiển được nhân vật mà không ai phải tự sửa file cấu hình, và gỡ ra sạch sẽ.

G2 đạt khi: nhận được trace thật từ cả hai CLI qua đường cài đặt sản phẩm (không phải hook cài tay), có chạy tool, kết thúc lượt, lỗi hoặc ngắt nếu quan sát được; agent chạy bình thường khi companion tắt; cấu hình không liên quan của người dùng không đổi sau khi cài rồi gỡ.

## 2. Mục tiêu, không làm, phản mục tiêu

Mục tiêu:
- Cài hook **cấp người dùng** (chủ dự án chọn) cho Claude Code và Codex, đóng gói thành **plugin** cài qua lệnh plugin chính thức của từng CLI (chủ dự án chọn cách 1).
- Lệnh `u2ac-setup` với `install`, `uninstall`, `status`, trên một lõi Rust dùng lại được (chủ dự án chọn phương án C: menu khay gọi lại lõi này ở P4).
- Cập nhật ma trận năng lực provider theo phiên bản đang dùng; đo lại độ trễ hook qua đường plugin.
- Kiểm đầu-cuối trên Linux và macOS; mỗi app Desktop kiểm riêng hoặc ghi `untested` kèm lý do.
- Sửa hai lỗi P1 chuyển sang: mất pose "hoàn thành" khi phiên kết thúc cùng nhịp; sự kiện có thể đảo thứ tự giữa các kết nối.

Không làm (để giai đoạn sau):
- Menu khay/cửa sổ cài đặt (P4). Đóng gói `.app`/`.deb`, ký, notarize (P4).
- Art mới, import gói nhân vật (P3). Asset-protocol TOCTOU (P4).
- Windows, Wayland, remote, MCP.

Phản mục tiêu (dù chạy được vẫn coi là hỏng):
- Làm hỏng, ghi đè hoặc để lại rác trong `~/.claude/settings.json`, `~/.codex/config.toml` hay plugin/hook khác của người dùng.
- Tự duyệt hook Codex thay người dùng, dùng `--dangerously-bypass-hook-trust`, hay sửa approval/sandbox/mạng.
- Hook làm chậm hoặc làm hỏng agent khi companion tắt, treo, hoặc socket sai quyền.
- Cài mà không hỏi, hoặc báo "đã cài xong" khi provider thực ra chưa gửi được sự kiện.

## 3. Ràng buộc

- Giữ nguyên: event schema v1, socket mặc định và quy tắc quyền (dir 0700, socket 0600, kiểm owner), hook fail-open với ngân sách connect + write 100 ms, không retry, không output, exit 0.
- Không đọc, sao chép hay ghi credential. Không lưu payload thô.
- Repo công khai: không commit art riêng, `.pi/`, cấu hình thật của người dùng hay trace thô.
- Kiểm thử tự động không được chạm cấu hình thật: luôn chạy với `HOME`/`CODEX_HOME` tạm. Cấu hình thật chỉ được chạm ở hai lúc, đều cần chủ dự án có mặt và cho phép trong phiên đó: phần thật của spike (§6.1, chủ dự án chọn cách A) và bước kiểm G2 cuối cùng. Mỗi lần: ghi hash/quyền file cấu hình trước, chỉ cài/gỡ bằng lệnh plugin chính thức, so lại sau khi gỡ.
- Văn bản cho người dùng bằng tiếng Việt; mã, schema, tên định danh bằng tiếng Anh; giao diện không hiện ID kỹ thuật.

## 4. Phương án đã cân nhắc

1. **Plugin cho cả hai CLI qua marketplace cục bộ** — *đã chọn*. Dùng đúng cơ chế mà các hook khác trên máy người dùng đang dùng (ponytail, ecc). Không tự sửa JSON/TOML của người dùng; gỡ bằng lệnh gỡ plugin. Rủi ro: phụ thuộc lệnh plugin của từng phiên bản CLI; chưa biết app Desktop có nạp plugin cài từ CLI không; đường dẫn plugin nằm trong cache.
2. **Tự gộp hook vào `~/.claude/settings.json` và `~/.codex/hooks.json`** (ADR-004 ban đầu). Chắc chắn app Desktop đọc được, đường dẫn cố định; nhưng phải tự viết gộp, sao lưu, phát hiện ghi đồng thời và gỡ đúng phần — chỗ dễ làm hỏng cấu hình nhất. **Chỉ dùng làm đường lùi cho provider nào mà spike (§6.1) chứng minh plugin không chạy được**, và khi đó phải có đủ sao lưu/rollback theo ADR-004.
3. Lai (plugin + gộp tay luôn có sẵn) — loại: gấp đôi mã và kiểm thử cho cùng kết quả.

Phạm vi cài: cấp người dùng là mặc định (chủ dự án chọn); cài cấp project là tuỳ chọn phụ, chỉ cần nếu spike cho thấy plugin không dùng được ở cấp người dùng — nếu không thì để ngoài P2.

## 5. Kiến trúc

```text
u2ac-setup (CLI)  ──►  u2ac_setup (lib, lõi)
                         ├─ provider: claude  ──► `claude plugin …`
                         ├─ provider: codex   ──► `codex plugin …`
                         └─ marketplace cục bộ: <data dir>/integrations/marketplace/
                                 plugins/u2ac/
                                   .claude-plugin/plugin.json  → hooks/claude.json
                                   .codex-plugin/plugin.json   → hooks/codex.json
                                   bin/u2ac-hook   (bản build cho máy này)
hook (trong plugin) ──socket mặc định──► u2ac-companion
```

- Crate mới `crates/setup`: lib `u2ac_setup` + bin `u2ac-setup`. Gọi CLI của provider bằng `std::process::Command` với danh sách tham số cố định (không qua shell), có timeout.
- Mẫu plugin nằm trong repo ở `integrations/plugin/` (manifest, marketplace, hai file hooks). `u2ac-setup install` dựng marketplace trong thư mục dữ liệu app từ mẫu này + `u2ac-hook` đặt cạnh `u2ac-setup` (cùng thư mục bin của bản build/artefact).
- Thư mục dữ liệu như P1: Linux `${XDG_DATA_HOME:-~/.local/share}/io.u2ac.companion`, macOS `~/Library/Application Support/io.u2ac.companion`.
- Câu lệnh hook dùng biến gốc plugin do provider cung cấp (ponytail dùng `CLAUDE_PLUGIN_ROOT` cho cả hai), ví dụ `"${CLAUDE_PLUGIN_ROOT}/bin/u2ac-hook" --provider codex`. Mục đích: nội dung lệnh không đổi giữa các phiên bản để Codex không đòi duyệt lại khi cập nhật (Codex lưu trust theo plugin, file hooks, sự kiện, hash lệnh và hash nội dung — xem `~/.codex/config.toml` `[hooks.state."<plugin>:<file>:<event>:0:0"]`). Phải được spike xác nhận.
- Danh sách sự kiện đăng ký: đúng bộ đã kiểm ở G0 cho từng provider (Claude: SessionStart, UserPromptSubmit, PreToolUse, PostToolUse, PostToolUseFailure, PermissionRequest, Stop, StopFailure, SubagentStart, SubagentStop, SessionEnd; Codex: bộ 10 hook ở `/tmp/u2ac-p0/scratch/.codex/hooks.json`). Timeout trong file hooks giữ như G0 (5 s; `SessionEnd` 2 s, Codex `SessionEnd`/`Interrupt` ≤ 3 s).

## 6. Hành vi

### 6.1 Spike đầu tiên (chặn mọi việc khác)

Trả lời có bằng chứng, trên Linux và Mac. Cơ chế cài/gỡ và bố cục file kiểm trong `HOME` tạm trước. Việc hook có thật sự gửi sự kiện không kiểm được trong `HOME` tạm (CLI chưa đăng nhập; không chép thông tin đăng nhập), nên kiểm trên **cấu hình thật** (chủ dự án chọn cách A): ghi hash/quyền `~/.claude/settings.json`, `~/.codex/config.toml` và danh sách plugin; cài plugin thử; chủ dự án duyệt hook Codex qua `/hooks` (khoảng 5 phút); chạy `claude -p` và `codex exec` trong thư mục tạm; gỡ bằng lệnh plugin; so lại hash và báo mọi khác biệt. Mac chỉ làm khi chủ dự án cho phép trong phiên đó.
1. `claude plugin marketplace add <thư mục cục bộ>` + cài plugin có chạy không; hook trong plugin có chạy với `claude -p` và phiên tương tác không.
2. Tương tự với `codex plugin marketplace add` + `codex plugin add`; hook có cần duyệt qua `/hooks` không; biến gốc plugin có được mở rộng trong lệnh không; nâng phiên bản plugin (nội dung hooks giữ nguyên) có đòi duyệt lại không.
3. Codex Desktop và Claude Desktop (Mac) có nạp plugin cài từ CLI không — cần chủ dự án thao tác trên app; không làm được thì ghi `untested`.
4. Các lệnh plugin có cần đăng nhập/mạng không.

Kết quả ghi vào `docs/integration/PROVIDER_CAPABILITIES.md`.

Tiêu chí loại plugin (controller quyết): một provider chỉ chuyển sang phương án 2 khi hook trong plugin **không chạy được** ở CLI trên Linux hoặc Mac, hoặc chỉ chạy được nhờ vượt trust/sửa approval. Phải duyệt lại sau khi cập nhật plugin, hay app Desktop không nạp plugin, là **giới hạn ghi vào tài liệu**, không phải lý do đổi cách cài. Đường lùi áp dụng cho cả provider trên mọi nền tảng (một provider chỉ có một cách cài), để ma trận kiểm thử nhỏ. Báo chủ dự án trước khi chuyển.

### 6.2 `u2ac-setup install`

1. Phát hiện từng provider: CLI có trên PATH không, phiên bản. Không có → bỏ qua provider đó, báo rõ.
2. In kế hoạch bằng tiếng Việt: provider nào, sẽ chạy lệnh plugin nào, thư mục marketplace sẽ tạo, việc người dùng phải làm sau đó (duyệt hook Codex). Hỏi xác nhận `[y/N]`; `--yes` để bỏ qua câu hỏi (dùng cho test và cho menu khay P4).
3. Dựng marketplace: ghi vào thư mục tạm cùng cấp rồi đổi tên nguyên tử; `bin/u2ac-hook` chép từ bản build kèm theo, quyền 0755, thư mục 0700. Chỉ người dùng hiện tại sở hữu.
4. Gọi lệnh plugin của từng provider. Đã cài cùng phiên bản → không làm gì (idempotent). Phiên bản khác → cập nhật bằng lệnh của provider.
5. Kết thúc: in trạng thái như `status`, và hướng dẫn duyệt hook Codex (`/hooks` trong CLI, hoặc Settings > Hooks trong app). Không bao giờ tự duyệt.
6. Lỗi giữa chừng: provider đã cài thành công giữ nguyên, provider lỗi báo lý do; exit khác 0. Không để marketplace dở dang.

### 6.3 `u2ac-setup uninstall`

Hỏi xác nhận; gỡ plugin `u2ac` bằng lệnh của từng provider; xoá marketplace cục bộ khỏi provider và xoá thư mục marketplace. Không động vào plugin, hook hay thiết lập khác.

Sao lưu và rollback trên đường plugin (controller quyết): không chép nội dung `settings.json`/`config.toml` ra chỗ khác, vì các file này có thể chứa thông tin nhạy cảm (ví dụ biến môi trường của MCP server). Thay vào đó: trước khi cài, ghi hash và quyền của các file cấu hình provider vào bản tóm tắt; nếu một lệnh provider lỗi giữa chừng, chạy lệnh gỡ tương ứng cho phần U2AC đã cài, rồi báo phần còn sót (file nào đổi so với hash ban đầu). Không ghi đè file cấu hình để "khôi phục". Đây là cách đáp ứng P2.2 "backup/rollback" trên đường plugin; sao lưu nội dung đầy đủ chỉ áp dụng cho phương án 2. Mục trust U2AC trong `~/.codex/config.toml` do Codex quản lý: không tự xoá; nếu Codex không tự dọn thì ghi chú trong tài liệu (mục thừa vô hại).

### 6.4 `u2ac-setup status`

Mỗi provider: CLI và phiên bản; plugin đã cài/bật chưa và phiên bản; (Codex) hook U2AC đã được duyệt chưa — chỉ đọc `config.toml`; `u2ac-hook` trong plugin có khớp bản đi kèm không. Chung: companion có đang nghe ở socket mặc định không; lần cuối nhận sự kiện của từng provider (xem §6.5). Cảnh báo nếu phát hiện đăng ký U2AC khác ngoài plugin, vì mỗi lần gọi hook sinh `event_id` mới nên hai đăng ký sẽ gửi trùng sự kiện. Phạm vi tìm (controller quyết): cấu hình cấp người dùng của hai provider và thư mục hiện tại (`.claude/settings*.json`, `.codex/hooks.json`); không quét cả máy. Thư mục thử G0 `/tmp/u2ac-p0/scratch` do controller tự gỡ hook trước bước G2. `--json` cho máy đọc.

### 6.5 Kiểm tra sức khoẻ sau cài (từ bài học G0)

G0: Codex Desktop lần đầu không gửi sự kiện nào dù hook đã bật, nguyên nhân chưa rõ. Vì vậy "đã cài" không đồng nghĩa "đang nhận sự kiện".
- `status` chỉ được khẳng định "companion đã nhận sự kiện từ provider X, N phút trước, kể từ khi app khởi động" — không khẳng định plugin hoạt động, vì sự kiện có thể đến từ đăng ký khác hoặc từ CLI trong khi app Desktop vẫn im lặng (controller quyết).
- Companion trả lời một truy vấn chỉ đọc trên socket: dòng `{"query":"status"}` → một dòng JSON `{"providers":{"claude":{"last_event_ms_ago":…,"events":…},"codex":{…}}}`, không chứa ID. Cùng kiểm tra peer UID như ingress; không cần `U2AC_TEST_CONTROL`. Đây là lựa chọn của controller: rẻ nhất để `status` biết provider có thực sự gửi tới không.
- `u2ac-setup status` hiển thị "chưa nhận sự kiện nào" và gợi ý: chạy một lệnh với agent, duyệt hook Codex, khởi động lại app Desktop.

### 6.6 Sửa lỗi chuyển từ P1

- **Mất "hoàn thành" khi phiên kết thúc cùng nhịp** (`sessions.rs`: `SessionEnded` xoá phiên ngay): khi phiên kết thúc mà `completed_at`, `failed_at` hoặc `interrupted_at` còn trong hạn trạng thái tạm thời (tương ứng 2 000 / 4 000 / 2 000 ms), giữ trạng thái đó tới hết hạn rồi mới bỏ phiên. Quy tắc này cũng giữ lỗi từ `tool.failed` vì sự kiện đó đặt `failed_at`, kể cả khi lượt chưa kết thúc; phiên đã kết thúc không còn được tính là phiên hoạt động. Sự kiện sau đó cho cùng khoá bắt đầu phiên mới. Thêm fixture vàng `session-ends-after-completion` (Rust + TS).
- **Đảo thứ tự giữa các kết nối**: ingress gán số thứ tự tăng dần lúc `accept()` (một luồng accept) và báo khi mỗi kết nối kết thúc. Runtime chỉ áp dụng một sự kiện khi mọi kết nối được accept trước nó đã giao xong hoặc đã đóng, chờ tối đa 250 ms; quá hạn thì áp dụng luôn (kết nối chậm/treo không được chặn sự kiện khác quá một nhịp). Đây là đảm bảo xuyên nhịp, không chỉ trong một nhịp (controller quyết). `u2ac-replay --delay-ms 0` với fixture Claude phải giữ đúng thứ tự (test).

## 7. Kiểm thử và bằng chứng

- Đơn vị/tích hợp (`cargo test`): lõi `u2ac_setup` với CLI giả (script ghi lại tham số, có thể giả lỗi/treo) — kế hoạch, idempotent, lỗi một provider, timeout, không có CLI, marketplace nguyên tử, quyền file; truy vấn status; hai sửa lỗi P1.
- Tích hợp với CLI thật trong `HOME`/`CODEX_HOME` tạm (Linux, CI khi có thể): install → status → install lần hai (không đổi) → uninstall → so sánh cây thư mục cấu hình trước/sau (chỉ khác phần do provider tự quản lý, liệt kê rõ).
- Bằng chứng không ảnh hưởng: `claude -p` và `codex exec` khi companion tắt, khi socket sai quyền, khi companion treo — exit 0, đo thêm thời gian. Đo lại độ trễ hook (p50/p95, 200 lần mỗi chế độ: vắng, stale, đang nghe) bằng cách chạy đúng câu lệnh hook đã cài trong plugin, như cách đo ở G0 — không tính thời gian provider gọi hook (controller quyết; đo phía provider cần hàng trăm lượt agent). Ghi thêm thời gian tổng của vài lượt `claude -p`/`codex exec` có và không có plugin để tham khảo.
- G2 trên cấu hình thật (cần chủ dự án cho phép trong phiên): Linux và Mac — cài, duyệt hook Codex, chạy có tool, kết thúc lượt, lỗi/ngắt nếu làm ra được, phiên tương tác; app Desktop từng cái hoặc `untested`; rồi gỡ và so sánh cấu hình. Báo cáo `docs/validation/G2_REPORT.md` dùng nhãn verified/observed/untested như G0/G1.
- Tài liệu: `docs/integration/HOOK_INSTALLATION.md` (cài, gỡ, xử lý sự cố, tiếng Việt); cập nhật `PROVIDER_CAPABILITIES.md`; ADR-006 "Cài hook cấp người dùng bằng plugin" (ADR-004 chuyển một phần sang SUPERSEDED); CI build và đưa `u2ac-setup` vào artefact macOS.

## 8. Đã quyết

| Quyết định | Ai quyết |
|---|---|
| Cài cấp người dùng làm mặc định | chủ dự án |
| Lệnh terminal ở P2, menu khay gọi lại cùng lõi ở P4 | chủ dự án |
| Đóng gói thành plugin; gộp tay chỉ là đường lùi theo từng provider sau spike | chủ dự án |
| Spike kiểm hook thật trên cấu hình thật, cài rồi gỡ ngay, so hash (cách A) | chủ dự án |
| Marketplace cục bộ trong thư mục dữ liệu app, hook binary nằm trong plugin, lệnh dùng biến gốc plugin | controller |
| Truy vấn `{"query":"status"}` chỉ đọc trên socket để kiểm sức khoẻ | controller |
| Không tự xoá mục trust Codex khi gỡ | controller (theo Plan §5.2: không sửa approval) |
| Hai sửa lỗi P1 nằm trong P2 | controller (đã hẹn ở G1) |
| Cài cấp project ngoài phạm vi P2 trừ khi spike buộc phải có | controller |
| Tiêu chí loại plugin và phạm vi đường lùi (§6.1) | controller |
| Không chép nội dung cấu hình; rollback = gỡ phần U2AC + báo phần sót (§6.3) | controller |
| `status` chỉ báo "đã nhận sự kiện", không báo "plugin hoạt động"; chỉ tìm đăng ký trùng ở cấp người dùng và thư mục hiện tại (§6.4–6.5) | controller |
| Giữ thứ tự xuyên nhịp, chờ tối đa 250 ms (§6.6) | controller |
| Đo độ trễ bằng lệnh hook đã cài, không qua provider (§7) | controller |

## 9. Để lại cho người làm

- Cấu trúc file trong `crates/setup`, cách giả CLI trong test, định dạng in của `status`.
- Tên marketplace (đề xuất `u2ac-local`) và plugin (`u2ac`), phiên bản plugin lấy từ phiên bản workspace.
- Cách phát hiện plugin đã cài (lệnh `list` của provider hay đọc file trạng thái của provider — ưu tiên lệnh chính thức).
