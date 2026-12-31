# Đối chiếu tư thế Rose 2D và bản thử v19

Trong [manifest](../../characters/rose-chibi/manifest.json), 18 trạng thái và 81 mục poses dùng chung 7 ảnh. Bảng liệt kê 92 tên tệp khác nhau sau khi bỏ tiền tố dsh-whale-, state- và đuôi .webp. Cột cuối so ý định với các hàm tạo tư thế. Chưa xác minh từng đường gọi trong WebView hay độ giống hình.

| Ý định | Ảnh 2D | Đối ứng 3D hoặc phần thiếu |
|---|---|---|
| Nghỉ, chào, ngủ và chưa rõ | idle-cute, greet, sleep, abstract | idle, greet, sleeping, unknown |
| Gật, ghi sổ, đọc và dò dòng | thinking, work-idea, curious, work-debug | processing gật rồi ghi sổ. planning đưa tay lên cằm, ngước mắt rồi ghi tiếp. reading đọc hai dòng, searching đảo mắt tìm trên hai trang |
| Gõ, theo dõi kiểm thử và nhiều phiên | running, work-pat, work-deploy, work-review, work-boss | working gõ chậm hơn coding. terminal gõ rồi nhìn sang một bên màn hình. testing nhấn một phím, nghiêng đầu chờ. multi_agent nhìn lần lượt hai phía |
| Duyệt, lỗi, ngắt, mất kết nối, xong lượt | meme-worship, failure, meme-doubt, afk, success | waiting, error, interrupted, disconnected, completed |
| Chạm, bấm ba lần và kéo | react-head, react-belly, react-tail, star, meme-kyun, meme-heart, pick-up | head, belly, tail, burst, drag |
| Ăn, chọc và khen | daily-eat, eat, angry, meme-no, waiting, meme-wakuwaku, bold | feed, poke, praise |
| Nép trái, phải và dưới | settings-peek, workbench-peek, home-peek | dock-left, dock-right, dock-bottom |
| Khi rảnh | daily-stretch, meme-music, cool-shades | Vươn vai, ngân nga và chỉnh kính, mỗi lượt tối đa một lần |
| Uống, chào và giữ ấm | daily-coffee, meme-peace, weather-cold | Nhấp cà phê 2,6 giây, giơ chữ V và nháy mắt 1,8 giây, xoa tay 2,2 giây. Dùng bộ chọn thời điểm, tháng và thời tiết sẵn có |
| Biến thể xong lượt | work-celebrate, celebrate, daily-done, meme-yes, levelup, achievement, game-win, game-happy | completed nhấc nhẹ vai và tay rồi thả lỏng, ngẩng lên cười. Chưa tách từng biến thể. Không biểu thị kết quả kiểm thử |
| Biến thể ngắt | meme-sike, meme-broke, meme-cry, meme-shock, meme-smile-pain, game-lose, meme-omg | Chỉ có dáng ngắt chung |
| Biến thể công việc | work-slack, work-slack-phone, work-meeting, work-deadline, tool, game-think, work-ram | Có cử chỉ suy ngẫm trong planning. Chưa chọn động tác riêng theo từng ảnh |
| Thời tiết và lễ | weather-rain-happy, weather-snow, weather-thunder, weather-umbrella, festival-christmas, festival-halloween, festival-mid-autumn, festival-spring, valentine | Các mục này chưa có cử chỉ riêng |
| Sinh hoạt và nét mặt còn lại | balance-low, blush, daily-cooking, daily-fishing, daily-gaming, daily-melt, daily-painting, daily-pajama, daily-picnic, daily-shower, game-cheat, meme-doge, meme-ojisan, meme-smug, night, sweep, tail-swing, teasing, wink, work-sleep | Chưa có động tác riêng |

Trong năm chuỗi motion.clips, walk và stand tương ứng bước đi và đứng lên/ngồi xuống. typing gõ hữu hạn rồi giữ tay trên phím. lion-dance có 27 mốc trong 6 giây. Rose chào, đảo đầu sang hai bên, hạ gối, nhảy, tiếp đất, lắc bờm rồi cúi chào. Hàm và mí của đầu lân có chuyển động riêng. Các động tác ngắn như chỉnh kính và ngáp chỉ thay thế một phần fidget.

Chỉ diễn tự động khi được phép theo mức chủ động, cửa sổ, con trỏ và tùy chọn giảm chuyển động. Khi một lượt được che bởi phản ứng khác, Rose không phát lại lượt đó. Bánh và cốc hiện sau khi hai tay đã nâng lên. Đã kiểm các mốc tiêu biểu ở bốn cỡ trong [kế hoạch triển khai](../../docs/superpowers/plans/2026-12-31-rose-3d-companion.md).

Phần công việc tham khảo cách [Whale Musume](https://github.com/Sutera-Diffusus/dsh-whale-musume) phân biệt công cụ và cách [Whale Pet](https://github.com/luweiyabo/dsh-whale-pet) gắn suy nghĩ, ghi chép với trạng thái. Các góc khớp và nhịp chuyển động được dựng riêng cho Rose v19. Sổ giữ nguyên hai trang khi mắt chuyển dòng.
