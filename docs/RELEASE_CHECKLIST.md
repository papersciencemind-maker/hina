# Checklist phát hành bản đầu tiên (v0.1.0) lên GitHub

Mục tiêu: một bản Hina chạy ổn trên Linux, ai cũng tải về dùng được, và người khác có thể đóng góp.

Ký hiệu: **[x]** đã xong · **[ ]** cần làm · ⚠️ = phải xong trước khi để repo ở chế độ public.

---

## 1. Pháp lý và quyền riêng tư ⚠️

- [x] Không có API key hay token trong lịch sử git (đã quét toàn bộ history).
- [x] `user_profile.md`, `hina_persona.md` chưa từng được commit.
- [x] Giấy phép code: `LICENSE` (MIT) ở gốc repo; ghi trong `package.json` và `Cargo.toml`.
- [x] ⚠️ **Giấy phép hình Hina: CC BY-NC 4.0** (`skins/LICENSE.md`): được sửa và chia sẻ, phải ghi nguồn, không dùng thương mại.
- [x] Gemini: điều khoản AI tạo sinh của Google cho phép dùng ảnh đầu ra cả cá nhân lẫn thương mại; người dùng tự chịu trách nhiệm nếu ảnh giống nhân vật/tác phẩm đã được bảo hộ. Ảnh có thủy vân SynthID. Đã ghi nguồn gốc trong README và `skins/LICENSE.md`.
- [ ] Nếu có dùng ComfyUI hay công cụ tạo video khác: kiểm tra giấy phép của mô hình/công cụ đó.
- [x] Thêm giấy phép font **Patrick Hand** (SIL OFL) vào `src/assets/fonts/OFL.txt`.
- [x] ⚠️ **Email trong commit:** repo trên GitHub bắt đầu từ một commit gộp duy nhất, tác giả dùng email `@users.noreply.github.com`.
- [x] `docs/SPECIFICATION.md` và `docs/V2_BUILD_PLAN.md`: giữ lại làm tài liệu thiết kế.

## 2. Hoàn thiện sản phẩm v1

**Skin maid** (hiện chỉ có 9 trạng thái, các trạng thái khác mượn tư thế gần giống)
- [ ] Làm sạch nền animation uống nước (`art/maid/animations/water/`) rồi build lại.
- [ ] Thêm ít nhất các tư thế hay gặp: `thinking` (chờ AI), `speaking`, `listening` (đang gõ), `working` (đang dùng công cụ).
- [x] Đổi icon app: mặt Hina trong khung tròn (nguồn `art/app-icon.png`, tạo bằng `npx tauri icon art/app-icon.png`).
- [ ] Kiểm tra click areas (Ctrl+Shift+H) cho từng tư thế.

**Trải nghiệm lần đầu**
- [ ] Chạy thử trên một tài khoản/máy sạch: chưa có Ollama, chưa có API key. Hina phải hướng dẫn rõ cách cài AI thay vì chỉ báo lỗi.
- [x] Ngôn ngữ mặc định là tiếng Anh (người dùng đổi trong Settings → General).
- [ ] (Sau beta) Tự chọn ngôn ngữ theo ngôn ngữ hệ thống.
- [ ] Onboarding (hỏi tên, ngày sinh) chạy trọn vẹn.

**Những phần chưa được kiểm tra thực tế**
- [ ] AI trả lời khi gửi file không kèm tin nhắn (tự quyết định tóm tắt hay làm theo).
- [ ] Kéo thả file lên Hina để đính kèm vào chat.
- [ ] Hiệu ứng chuyển tư thế (crossfade) nhìn có mượt không.
- [ ] Nhắc uống nước / vươn vai đến đúng giờ; Hina ngủ sau 10–15 phút, ngủ trưa 11:45–13:00, ngủ đêm từ 22:30, ngủ gật 21:30–22:30 và 05:00–07:30; nhắc nhở ban ngày đánh thức Hina; thỉnh thoảng ngồi beanbag.
- [ ] Ứng dụng chạy liên tục vài ngày không bị rò bộ nhớ.
- [ ] Lịch công việc (📅): thêm việc, nhắc đúng giờ bắt đầu, báo hết giờ, đọc việc hôm nay khi mở lần đầu trong ngày / lúc 8:00 (không có việc thì báo không có), tin này nằm trong chat; nhắn trong chat để Hina tự điền lịch.
- [ ] Bộ đếm giờ (⏱️): chạy 2–3 bộ cùng lúc, hết giờ Hina báo và có thông báo hệ thống (kể cả khi chatbox đóng).
- [ ] Lịch sử chat: có giờ gửi, vạch chia ngày; tắt mở lại Hina vẫn thấy tin cũ, kéo lên xem được ngày trước; 🧹 tạo vạch "Cuộc trò chuyện mới".
- [ ] Bộ nhớ: sau một cuộc trò chuyện dài (khoảng 40 tin) hoặc khi bấm 🧹, `memory/buffer.md` có tóm tắt mới; hỏi lại chuyện cũ thì Hina tìm ra.
- [ ] Cài đặt → Hồ sơ → Bộ nhớ & lịch sử chat: thanh dung lượng, giữ lịch sử, giới hạn, xoá lịch sử (vào Thùng rác).
- [ ] Viết tài liệu: nhờ viết 1 file `.docx` và 1 file `.pdf`; thẻ Mở / Mở thư mục hoạt động; sửa 1 file `.docx` đính kèm → bản sửa nằm trong Tài liệu của Hina, file gốc không đổi.
- [ ] Plugin: Cài đặt → Plugin hiện đúng npx/uvx; bấm Dùng ở Fetch → Thêm → Bật → nhờ Hina đọc một link; tìm "github" trong kho MCP ra kết quả; plugin đòi khoá ví bị cảnh báo đỏ; khoá API nằm trong keyring, không có trong plugin.json.
- [ ] Đa ngôn ngữ: nhắn tiếng Việt khi giao diện đang là tiếng Anh → Hina trả lời tiếng Việt.
- [ ] Menu model không còn làm chatbox thu nhỏ khi chưa ghim; chỉ hiện provider đã có key và đã lấy danh sách model.
- [ ] Plugin: thêm thử một máy chủ MCP (ví dụ `uvx mcp-server-fetch`), bật lên, nhờ Hina dùng.
- [ ] Chat bằng Claude qua API (Settings → AI → Claude): nhập API key từ console.anthropic.com, thử Daily (`claude-haiku-5-5`) và Deep thinking (`claude-sonnet-5-5`).

**Nền tảng**
- [ ] Linux X11 (đang dùng): AppImage và .deb cài được, chạy được.
- [ ] Linux **Wayland**: cửa sổ trong suốt và click xuyên qua có hoạt động không. Nếu không, ghi rõ trong README.
- [x] Windows / macOS: workflow phát hành build `-setup.exe` và `.dmg` (chưa ký, ghi "thử nghiệm" trong README); CI kiểm tra biên dịch trên cả hai.
- [ ] Windows / macOS: có người chạy thử thật (kêu gọi trong README).

**Phiên bản**
- [x] Thống nhất số phiên bản: `package.json` đang là `0.2.0`, `tauri.conf.json` và `Cargo.toml` là `0.1.0`. Đặt cả ba là `0.1.0`.
- [ ] Đổi `authors` trong `Cargo.toml` và kiểm tra `identifier` (`com.hina.pet`) có ổn lâu dài không (đổi sau sẽ mất dữ liệu người dùng).

## 3. Repo gọn gàng cho người đóng góp

- [x] Cấu trúc repo: `HINA_MAID/` là gốc repo; `art_library/` và hồ sơ cá nhân nằm ngoài, cạnh thư mục này.
- [ ] Gộp nhánh `v2` vào nhánh chính và đổi tên `master` → `main`.
- [ ] Xóa `to_delete/` trên máy (27 GB, đã nằm ngoài git).
- [x] **Hình gốc của skin** không công khai; chỉ hình đã tách nền trong `skins/` được phát hành.
- [x] README tiếng Anh cho người ngoài: ảnh các dáng của Hina, tính năng, cách cài, cách chọn AI, ghi chú beta, lời kêu gọi đóng góp.
- [ ] (Tùy chọn) GIF Hina trên desktop thật; `README.vi.md`.
- [x] `CONTRIBUTING.md`: cách chạy dev, chạy test (`npm test`, `cargo test`), quy ước commit, cách thêm ngôn ngữ, cách làm skin (trỏ tới `docs/SKIN_GUIDE.md`).
- [ ] `CODE_OF_CONDUCT.md` (Contributor Covenant): có thể tạo nhanh trên GitHub (Insights → Community Standards).
- [x] `SECURITY.md`: cách báo lỗ hổng riêng tư (Hina đọc file và chạy công cụ, nên quan trọng).
- [x] `CHANGELOG.md` bắt đầu từ v0.1.0.
- [x] Mẫu issue (báo lỗi, đề xuất tính năng, skin mới) và mẫu pull request trong `.github/`.
- [ ] Bật *Private vulnerability reporting* (Settings → Code security) để `SECURITY.md` dùng được.
- [ ] Gắn nhãn `good first issue` cho vài việc nhỏ (ví dụ: thêm ngôn ngữ, thêm tư thế, hỗ trợ Windows).

## 4. Tự động hóa (GitHub Actions)

- [x] CI cho mỗi pull request: `npx tsc --noEmit`, `npx vitest run`, `cargo clippy`, `cargo test`.
- [x] Workflow phát hành (`.github/workflows/release.yml`, tạo Release nháp): khi tạo tag `v*`, build AppImage + .deb bằng `tauri-action` và đính vào GitHub Release.
- [x] Tự cập nhật (Tauri updater): Hina đọc `latest.json` của release mới nhất (kể cả beta), báo người dùng, cài và tự khởi động lại.
- [ ] Tạo khóa ký một lần: `npx tauri signer generate -w ~/.tauri/hina.key`, đưa khóa công khai (`hina.key.pub`) vào `plugins.updater.pubkey` trong `src-tauri/tauri.conf.json`, lưu khóa bí mật và mật khẩu vào secret `TAURI_SIGNING_PRIVATE_KEY` và `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` của repo. Giữ bản sao khóa bí mật ở nơi an toàn: mất khóa thì người dùng cũ không nhận được cập nhật nữa.
- Mỗi lần phát hành: tăng `version` trong `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml` và `package.json` (ví dụ `0.2.0-beta.1`; lưu ý `0.1.0-beta.3` bị xem là *cũ hơn* `0.1.0`), tag trùng số đó (`v0.2.0-beta.1`), rồi **Publish** Release nháp. Release nháp chưa publish thì Hina chưa thấy.

## 5. Đưa lên GitHub

- [ ] Tạo repo trên GitHub (để **private** trước để kiểm tra).
- [ ] Thêm remote và push nhánh chính.
- [ ] Kiểm tra lại trên giao diện GitHub: không có file cá nhân, README hiển thị đúng, ảnh hiện được.
- [ ] Tạo tag `v0.1.0-beta.1` (có dấu `-` nên tự đánh dấu pre-release), để CI build Linux/Windows/macOS và tạo Release nháp.
- [ ] Viết mô tả repo, thêm topics (`desktop-pet`, `tauri`, `ai-assistant`, `anime`…), bật **Discussions**.
- [ ] Chuyển repo sang **public**.
- [ ] Giới thiệu (Reddit r/linux, cộng đồng Tauri, nhóm dev Việt Nam…).

## 6. Sau v1 (lộ trình gợi ý)

- Hỗ trợ Windows và macOS.
- Thêm skin (`art_library/` đã có sẵn các bộ trang phục: casual, sundress, long_hair…).
- Thêm tư thế và animation cho maid (đọc sách, ăn vặt, tập thể dục, chơi).
- Đọc ảnh và PDF scan (OCR).
- Kho skin do cộng đồng đóng góp.
