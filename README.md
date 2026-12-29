# PhuongAnh Speech — C1 English Text-to-MP3 Studio

Web ứng dụng viết bằng **Rust (Axum)** kết hợp **Microsoft Edge Neural TTS** (miễn phí 100%, không cần API Key) để chuyển văn bản tiếng Anh sang file **MP3 phát âm chuẩn C1** phục vụ luyện biên & phiên dịch.

## Tính năng chính
- **Giọng đọc Neural chuẩn C1:** Anh-Anh (`en-GB-SoniaNeural`, `en-GB-RyanNeural`, `en-GB-LibbyNeural`), Anh-Mỹ (`en-US-AndrewNeural`, `en-US-AriaNeural`, `en-US-EmmaNeural`, `en-US-BrianNeural`), Anh-Úc & Anh-Ireland.
- **Tách câu & mệnh đề thông minh:** Giữ nguyên từ viết tắt (`Mr.`, `Dr.`, `U.S.`, `e.g.`), tùy chọn tách thêm mệnh đề dài (`>18 từ`) để dễ nhớ khi dịch nói.
- **Chèn khoảng nghỉ bằng Pure Rust (không cần FFmpeg):**
  - **Nghỉ động (Dynamic Pause):** Tự tính thời gian nghỉ theo độ dài từng câu (chuẩn phiên dịch nối tiếp).
  - **Nghỉ cố định (Fixed Pause):** 1s – 12s sau mỗi câu.
  - **Chế độ lặp (Shadowing):** Đọc 1 lần hoặc 2 lần (có tùy chọn lần 1 chậm hơn `-15%` để nghe kỹ).
- **Nghe thử từng câu trực tiếp** và **tải file `.mp3`** hoàn chỉnh.

## Chạy trên máy (Local)
```bash
cargo run --release
```
Mở trình duyệt tại `http://localhost:3000`.

## Deploy miễn phí lên Render.com
Repo đã có sẵn `Dockerfile` (multi-stage build gọn nhẹ) và `render.yaml`:
1. Push repo lên GitHub (`phuonganhspeech`).
2. Vào [Render.com](https://render.com) → **New + → Blueprint** (hoặc **Web Service** chọn Docker) → chọn repo `phuonganhspeech` → gói **Free** → **Deploy**.
