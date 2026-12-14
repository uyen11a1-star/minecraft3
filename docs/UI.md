# Giao diện (UI) — Milestone UI pass 1

Toàn bộ UI là Kotlin thuần (Android View + Canvas), vẽ pixel-art bằng code, nằm đè lên SurfaceView của engine.
Không dùng asset có bản quyền. Font: VT323 (SIL OFL, xem `app/src/main/assets/fonts/VT323-OFL.txt`).

## Màn hình
- **Title**: logo chữ khối, nút Chơi / Cài đặt / Thoát, nền = `PanoramaView`.
- **HUD** (khi chơi): tâm ngắm, hotbar 9 ô (chạm để chọn), tim + đói (tạm thời luôn đầy, chưa có gameplay), nút tạm dừng, FPS (bật trong Cài đặt).
- **Tạm dừng**: Tiếp tục / Cài đặt / Về màn hình chính. Nút Back của Android cũng bật/tắt tạm dừng; app bị ẩn tự tạm dừng.
- **Cài đặt**: độ nhạy xoay (có tác dụng ngay), hiện FPS (có tác dụng), chất lượng LOW/BALANCED/HIGH và tầm nhìn (mới lưu, chưa tác dụng: chờ Milestone 03 / 02).

## Chỗ để thiết kế panorama xoay
`ui/Panorama.kt`: implement `PanoramaProvider` rồi gán `panorama.provider = ...` trong `MainActivity.onCreate`.
**Đã dùng**: title phát video lặp `assets/panorama_loop.mp4` qua `ui/VideoPanorama.kt` (MediaPlayer + TextureView, câm, cắt giữa cho vừa màn, nền đất tĩnh bên dưới làm dự phòng). Hướng `PanoramaProvider` bên dưới vẫn còn.
`animated = true` thì view tự vẽ lại mỗi khung, dùng `timeNanos` để chuyển động. Hiện đang là nền đất tĩnh.

## Chưa làm
Inventory/crafting UI, item icon trong hotbar, nút nhảy/đập/đặt block (chờ gameplay), hiệu ứng âm thanh nút bấm.
