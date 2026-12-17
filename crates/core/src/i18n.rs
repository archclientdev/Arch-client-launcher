//! UI strings in English / Vietnamese in ONE table (key, English, Vietnamese) so both languages always have every key.
use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang { En, Vi }

impl Lang {
    pub fn code(self) -> &'static str { match self { Lang::En => "en", Lang::Vi => "vi" } }
    pub fn from_code(c: &str) -> Lang { if c.starts_with("vi") { Lang::Vi } else { Lang::En } }
}

/// Guesses the language from environment variables / the system locale.
pub fn detect() -> Lang {
    for k in ["LC_ALL", "LC_MESSAGES", "LANG", "LANGUAGE"] {
        if let Ok(v) = std::env::var(k) { if !v.is_empty() { return Lang::from_code(&v.to_lowercase()); } }
    }
    if cfg!(windows) {
        if let Some(o) = crate::platform::run_capture("powershell", &["-NoProfile", "-Command", "(Get-UICulture).Name"]) { return Lang::from_code(&o.trim().to_lowercase()); }
    } else if cfg!(target_os = "macos") {
        if let Some(o) = crate::platform::run_capture("defaults", &["read", "-g", "AppleLanguages"]) { return if o.contains("vi") { Lang::Vi } else { Lang::En }; }
    }
    Lang::En
}

pub fn resolve(cfg_lang: &str, detected: &str) -> Lang {
    match cfg_lang { "vi" => Lang::Vi, "en" => Lang::En, _ => if detected.is_empty() { detect() } else { Lang::from_code(detected) } }
}

fn map() -> &'static HashMap<&'static str, (&'static str, &'static str)> {
    static M: OnceLock<HashMap<&'static str, (&'static str, &'static str)>> = OnceLock::new();
    M.get_or_init(|| TABLE.iter().map(|(k, e, v)| (*k, (*e, *v))).collect())
}

pub fn t(lang: Lang, key: &str) -> &'static str {
    match map().get(key) { Some((e, v)) => if lang == Lang::Vi { v } else { e }, None => "?" }
}

/// Replaces {name} placeholders with values.
pub fn tf(lang: Lang, key: &str, args: &[(&str, &str)]) -> String {
    let mut s = t(lang, key).to_string();
    for (k, v) in args { s = s.replace(&format!("{{{k}}}"), v); }
    s
}

pub fn keys() -> Vec<&'static str> { TABLE.iter().map(|t| t.0).collect() }

pub const TABLE: &[(&str, &str, &str)] = &[
    // --- navigation
    ("nav_home", "Home", "Tổng quan"), ("nav_files", "Files", "Thư mục"), ("nav_mods", "Mods", "Mods"),
    ("nav_optimize", "Optimize", "Tối ưu"), ("nav_browser", "Browser", "Trình duyệt"), ("nav_console", "Console", "Console"),
    ("nav_settings", "Settings", "Cài đặt"), ("nav_website", "Website", "Website"),
    ("sub_home", "Minecraft {ver} · {loader}", "Minecraft {ver} · {loader}"),
    ("sub_files", "Contents of the game folder", "Nội dung trong thư mục game"),
    ("sub_mods", "Modrinth: mods, packs, shaders, modpacks", "Modrinth: mod, gói tài nguyên, shader, modpack"),
    ("sub_optimize", "Performance mods and system tuning", "Mod hiệu năng và tinh chỉnh hệ thống"),
    ("sub_browser", "Built-in web browser", "Trình duyệt tích hợp"),
    ("sub_console", "Launcher and game log", "Nhật ký launcher và game"), ("sub_settings", "Launcher options", "Tuỳ chọn launcher"),
    // --- status
    ("st_ready", "Ready", "Sẵn sàng"), ("st_busy", "Working", "Đang xử lý"), ("st_error", "Error", "Lỗi"),
    ("st_playing", "Playing", "Đang chơi"), ("st_playing_n", "Playing ×{n}", "Đang chơi ×{n}"),
    ("btn_play", "Play", "Chơi"), ("btn_play_another", "Launch another", "Mở thêm game"),
    ("btn_install_loader", "Install {loader}", "Cài {loader}"), ("btn_install_vanilla", "Download game files", "Tải file game"),
    ("btn_cancel", "Cancel", "Huỷ"), ("btn_stop", "Stop", "Dừng"),
    // --- home
    ("hero_title", "Minecraft {ver}", "Minecraft {ver}"),
    ("hero_installed", "{loader} is installed. Press Play to start.", "Đã cài {loader}. Bấm Chơi để vào game."),
    ("hero_missing", "{loader} is not installed yet. Game files, the loader and Java are downloaded when you press Play.", "Chưa cài {loader}. Khi bấm Chơi, launcher tải file game, loader và Java còn thiếu."),
    ("hero_modded_hint", "Pick a different loader to change where mods go.", "Đổi loader để mod được cài đúng chỗ."),
    ("ver_label", "Minecraft version", "Phiên bản Minecraft"), ("loader_label", "Loader", "Loader"), ("acc_label", "Account", "Tài khoản"),
    ("card_java", "Java", "Java"), ("card_ram", "Game memory", "Bộ nhớ cho game"), ("card_system", "System", "Hệ thống"),
    ("java_unchecked", "Not checked", "Chưa kiểm tra"), ("java_checking", "Checking…", "Đang kiểm tra…"),
    ("java_ok", "Java {v} found", "Có Java {v}"), ("java_installing", "Installing Java…", "Đang cài Java…"),
    ("java_fail", "Java install failed", "Cài Java thất bại"), ("java_missing", "Java {need} not installed (downloaded on Play)", "Chưa có Java {need} (tự tải khi chơi)"),
    ("java_old", "Java {v} is too old (need {need})", "Java {v} quá cũ (cần {need})"),
    ("ram_of", "{used} of {total} GB system RAM free", "Còn trống {used} / {total} GB RAM máy"), ("ram_suggest", "Suggested: {n} GB", "Gợi ý: {n} GB"),
    ("sys_cores", "{cores} cores", "{cores} nhân"), ("sys_core_one", "1 core", "1 nhân"),
    // --- files
    ("cat_mods", "Mods", "Mods"), ("cat_resourcepacks", "Resource packs", "Resource packs"), ("cat_shaderpacks", "Shaders", "Shaders"),
    ("cat_schematics", "Schematics", "Schematics"), ("files_dir", "Game folder", "Thư mục game"), ("btn_change_dir", "Change folder", "Đổi thư mục"),
    ("btn_open_dir", "Open folder", "Mở thư mục"), ("btn_refresh", "Refresh", "Làm mới"), ("btn_delete", "Delete selected", "Xoá mục đã chọn"),
    ("btn_add_file", "Add files…", "Thêm file…"), ("files_empty", "Nothing here yet.", "Chưa có tệp nào."), ("files_count", "{n} items", "{n} mục"),
    ("delete_title", "Delete {n} items?", "Xoá {n} mục?"), ("delete_body", "These files are removed from disk permanently.", "Các tệp sẽ bị xoá vĩnh viễn khỏi ổ đĩa."),
    ("btn_confirm_delete", "Delete", "Xoá"), ("deleted_n", "Deleted {n} items", "Đã xoá {n} mục"), ("added_n", "Added {n} files", "Đã thêm {n} tệp"),
    ("btn_disable", "Disable", "Tắt"), ("btn_enable", "Enable", "Bật"),
    // --- mods / modpack
    ("search_ph", "Search Modrinth…", "Tìm trên Modrinth…"), ("type_mod", "Mods", "Mods"), ("type_resourcepack", "Resource packs", "Resource packs"),
    ("type_shader", "Shaders", "Shaders"), ("type_modpack", "Modpacks", "Modpacks"), ("btn_download", "Download", "Tải"), ("btn_install", "Install", "Cài"),
    ("btn_open_page", "Web page", "Trang web"), ("btn_load_more", "Load more", "Tải thêm"), ("btn_search", "Search", "Tìm"), ("mods_searching", "Searching…", "Đang tìm…"),
    ("mods_found", "{n} results for Minecraft {ver}", "{n} kết quả cho Minecraft {ver}"), ("mods_empty", "No results for Minecraft {ver}", "Không có kết quả cho Minecraft {ver}"),
    ("mods_error", "Search failed: {err}", "Không tìm được: {err}"), ("mods_done", "Installed {name}", "Đã cài {name}"),
    ("mods_fail", "{name}: no build for Minecraft {ver}", "{name}: không có bản cho Minecraft {ver}"), ("mods_offline", "Cannot reach Modrinth.", "Không kết nối được Modrinth."),
    ("downloads_n", "{n} downloads", "{n} lượt tải"), ("btn_retry", "Retry", "Thử lại"), ("mods_vanilla", "Vanilla does not load mods. Pick Fabric, Quilt, Forge or NeoForge on Home.", "Vanilla không dùng mod. Chọn loader khác ở trang chủ."),
    ("pack_installed", "Installed modpacks", "Modpack đã cài"), ("pack_none", "No modpacks yet. Install one below or import a .mrpack file.", "Chưa có modpack. Cài một gói bên dưới hoặc nhập tệp .mrpack."),
    ("btn_import_pack", "Import .mrpack…", "Nhập .mrpack…"), ("pack_done", "Modpack {name} installed", "Đã cài modpack {name}"), ("pack_installing", "Installing modpack {name}…", "Đang cài modpack {name}…"),
    ("pack_loader", "{loader} · Minecraft {ver}", "{loader} · Minecraft {ver}"),
    // --- optimize
    ("opt_mods_title", "Performance mods", "Mod hiệu năng"), ("opt_mods_sub", "Builds that match your Minecraft version and loader", "Bản khớp phiên bản Minecraft và loader đang chọn"),
    ("opt_vanilla", "Vanilla has no mods. Pick Fabric, Quilt, Forge or NeoForge on Home.", "Vanilla không có mod. Chọn Fabric, Quilt, Forge hoặc NeoForge ở trang chủ."),
    ("opt_apply", "Apply", "Áp dụng"), ("opt_running", "Applying…", "Đang áp dụng…"), ("opt_done", "Optimization applied", "Đã áp dụng tối ưu"),
    ("opt_options_txt", "Also write an optimized options.txt", "Ghi thêm options.txt đã tối ưu"),
    ("sys_title_linux", "Linux tuning", "Tinh chỉnh Linux"), ("sys_title_windows", "Windows tuning", "Tinh chỉnh Windows"), ("sys_title_mac", "macOS tuning", "Tinh chỉnh macOS"),
    ("sys_sub", "Each option is saved immediately.", "Mỗi tuỳ chọn được lưu ngay."), ("btn_rescan", "Rescan hardware", "Quét lại phần cứng"),
    ("btn_install_tools", "Install gamemode / MangoHud", "Cài gamemode / MangoHud"), ("missing_cmd", "{cmd} is not installed", "Chưa cài {cmd}"), ("tweak_saved", "Option saved", "Đã lưu tuỳ chọn"),
    ("legacy_win_note", "Some Windows options need Windows 10 or newer and are skipped on this system.", "Một số tuỳ chọn Windows cần Windows 10 trở lên và sẽ bị bỏ qua trên máy này."),
    ("mod_sodium", "Replaces the renderer; large FPS gain", "Thay engine render; tăng FPS rõ rệt"), ("mod_lithium", "Optimizes game logic and ticking", "Tối ưu logic game và tick"),
    ("mod_starlight", "Faster lighting engine", "Engine ánh sáng nhanh hơn"), ("mod_ferrite-core", "Lower memory use", "Giảm dùng RAM"),
    ("mod_krypton", "Network stack optimizations", "Tối ưu mạng khi chơi server"), ("mod_lazydfu", "Faster startup", "Khởi động nhanh hơn"),
    ("mod_iris", "Shader support (needs Sodium)", "Hỗ trợ shader (cần Sodium)"), ("mod_modernfix", "Lower RAM use, faster startup", "Giảm RAM, khởi động nhanh hơn"),
    ("mod_entityculling", "Skips rendering hidden entities", "Không vẽ entity bị che"), ("mod_immediatelyfast", "Faster UI and immediate-mode drawing", "Vẽ giao diện nhanh hơn"),
    ("mod_embeddium", "Sodium-based renderer for Forge / NeoForge", "Renderer kiểu Sodium cho Forge / NeoForge"), ("mod_badoptimizations", "Small general optimizations", "Các tối ưu nhỏ chung"),
    ("mod_sodium-options-api", "Options API required by Embeddium", "API tuỳ chọn cho Embeddium"),
    ("tw_linux_gamemode", "gamemoderun", "gamemoderun"), ("tw_linux_gamemode_d", "Puts CPU and GPU in performance mode while playing", "Đưa CPU và GPU vào chế độ hiệu năng khi chơi"),
    ("tw_linux_mangohud", "MangoHud", "MangoHud"), ("tw_linux_mangohud_d", "FPS and temperature overlay in game", "Hiện FPS và nhiệt độ trong game"),
    ("tw_linux_glthread", "Threaded OpenGL", "OpenGL đa luồng"), ("tw_linux_glthread_d", "Mesa and NVIDIA; often 5–20% more FPS", "Mesa và NVIDIA; thường tăng 5–20% FPS"),
    ("tw_linux_shader_cache", "Shader cache", "Cache shader"), ("tw_linux_shader_cache_d", "Faster world loading from the second run", "Vào thế giới nhanh hơn từ lần chạy thứ hai"),
    ("tw_linux_allocator", "jemalloc / mimalloc", "jemalloc / mimalloc"), ("tw_linux_allocator_d", "Less JVM memory bloat and fewer stutters", "JVM bớt phình RAM, bớt giật"),
    ("tw_linux_thp", "Huge pages + NUMA", "Huge pages + NUMA"), ("tw_linux_thp_d", "Shorter garbage-collection pauses", "Giảm giật khi dọn rác bộ nhớ"),
    ("tw_linux_dgpu", "Use discrete GPU", "Dùng GPU rời"), ("tw_linux_dgpu_d", "For laptops with two GPUs", "Cho laptop có hai GPU"),
    ("tw_linux_no_vsync", "Disable VSync in driver", "Tắt VSync ở driver"), ("tw_linux_no_vsync_d", "Lower input latency", "Giảm độ trễ đầu vào"),
    ("tw_linux_wm_fix", "Fix blank window", "Sửa cửa sổ trống"), ("tw_linux_wm_fix_d", "For i3, sway, bspwm and similar", "Cho i3, sway, bspwm…"),
    ("tw_linux_system_glfw", "System GLFW", "GLFW của hệ thống"), ("tw_linux_system_glfw_d", "Smoother on Wayland", "Chạy Wayland mượt hơn"),
    ("tw_linux_high_priority", "High CPU priority", "Ưu tiên CPU cao"), ("tw_linux_high_priority_d", "Runs with nice -5", "Chạy với nice -5"),
    ("tw_linux_zgc", "ZGC instead of G1", "ZGC thay G1"), ("tw_linux_zgc_d", "Only used with 8 GB or more", "Chỉ có tác dụng khi cấp từ 8 GB"),
    ("tw_win_gpu_pref", "High-performance GPU", "GPU hiệu năng cao"), ("tw_win_gpu_pref_d", "Sets Java to use the discrete GPU (Windows 10+)", "Cho Java dùng GPU rời (Windows 10+)"),
    ("tw_win_gamemode", "Windows Game Mode", "Windows Game Mode"), ("tw_win_gamemode_d", "Prioritizes the game over background tasks", "Ưu tiên game hơn tác vụ nền"),
    ("tw_win_high_priority", "High CPU priority", "Ưu tiên CPU cao"), ("tw_win_high_priority_d", "Starts the game with high priority", "Chạy game với mức ưu tiên cao"),
    ("tw_win_power_plan", "High-performance power plan", "Chế độ nguồn hiệu năng cao"), ("tw_win_power_plan_d", "Active only while the game runs", "Chỉ bật khi game đang chạy"),
    ("tw_win_disable_dvr", "Turn off Game DVR", "Tắt Game DVR"), ("tw_win_disable_dvr_d", "Stops background recording", "Ngừng ghi hình nền"),
    ("tw_win_disable_fso", "Fullscreen optimizations off", "Tắt Fullscreen Optimizations"), ("tw_win_disable_fso_d", "Can fix stutter in fullscreen", "Có thể sửa giật ở toàn màn hình"),
    ("tw_win_zgc", "ZGC instead of G1", "ZGC thay G1"), ("tw_win_zgc_d", "Only used with 8 GB or more", "Chỉ có tác dụng khi cấp từ 8 GB"),
    ("tw_mac_caffeinate", "Prevent sleep while playing", "Không cho máy ngủ khi chơi"), ("tw_mac_caffeinate_d", "Runs the game under caffeinate", "Chạy game dưới caffeinate"),
    ("tw_mac_high_priority", "High CPU priority", "Ưu tiên CPU cao"), ("tw_mac_high_priority_d", "Runs with nice -5", "Chạy với nice -5"),
    ("tw_mac_zgc", "ZGC instead of G1", "ZGC thay G1"), ("tw_mac_zgc_d", "Only used with 8 GB or more", "Chỉ có tác dụng khi cấp từ 8 GB"),
    // --- console
    ("btn_clear", "Clear", "Xoá"), ("btn_save_log", "Save .txt", "Lưu .txt"), ("btn_copy", "Copy", "Sao chép"), ("btn_open_logs", "Error logs", "Thư mục lỗi"),
    ("log_saved", "Saved: {path}", "Đã lưu: {path}"), ("log_copied", "Console copied", "Đã sao chép console"),
    // --- settings
    ("set_general", "General", "Chung"), ("set_language", "Language", "Ngôn ngữ"), ("lang_auto", "Automatic", "Tự động"), ("lang_vi", "Tiếng Việt", "Tiếng Việt"), ("lang_en", "English", "English"),
    ("set_ver_kind", "Version list", "Danh sách phiên bản"), ("kind_release", "Releases", "Release"), ("kind_snapshot", "+ Snapshots", "+ Snapshot"), ("kind_all", "All (incl. beta/alpha)", "Tất cả (gồm beta/alpha)"),
    ("set_isolate", "Separate folder per loader", "Tách thư mục theo loader"), ("set_isolate_d", "Each loader and version gets its own mods, saves and config", "Mỗi loader và phiên bản có mods, saves, config riêng"),
    ("set_minimize", "Minimize launcher when the game starts", "Thu nhỏ launcher khi vào game"),
    ("set_java", "Java", "Java"), ("set_java_path", "Java path", "Đường dẫn Java"), ("btn_browse", "Browse…", "Chọn…"), ("btn_install_java", "Install Java", "Cài Java"),
    ("set_memory", "Memory", "Bộ nhớ"), ("ram_hint", "Capped at 75% of system RAM so the OS does not kill the game. Suggested: {n} GB.", "Tối đa 75% RAM máy để hệ điều hành không đóng game. Gợi ý: {n} GB."),
    ("set_account", "Accounts", "Tài khoản"), ("acc_ms", "Microsoft", "Microsoft"), ("acc_offline", "Offline", "Offline"), ("acc_active", "In use", "Đang dùng"), ("acc_use", "Use", "Dùng"),
    ("acc_remove", "Remove", "Xoá"), ("acc_relogin", "Sign in again", "Đăng nhập lại"), ("acc_add_offline", "Add offline account", "Thêm tài khoản offline"),
    ("acc_name_ph", "Player name", "Tên người chơi"), ("btn_add", "Add", "Thêm"), ("acc_bad_name", "Name must be 3–16 letters, digits or _", "Tên cần 3–16 ký tự chữ, số hoặc _"),
    ("acc_dup", "{name} is already running; servers kick duplicate sessions", "{name} đang chạy rồi; server sẽ đá phiên trùng"),
    ("acc_expired", "{name}: sign-in expired, please sign in again", "{name}: phiên đăng nhập hết hạn, hãy đăng nhập lại"), ("acc_refresh_fail", "Could not refresh {name}: {err}", "Không làm mới được {name}: {err}"),
    ("client_id", "Azure client_id", "Azure client_id"), ("btn_login", "Add Microsoft account", "Thêm tài khoản Microsoft"), ("login_need_id", "Enter an Azure client_id first", "Hãy điền Azure client_id trước"),
    ("login_wait", "Finish signing in in your browser…", "Hoàn tất đăng nhập trong trình duyệt…"), ("login_ok", "Signed in: {name}", "Đã đăng nhập: {name}"),
    ("login_timeout", "Sign-in timed out", "Hết thời gian chờ đăng nhập"), ("login_no_game", "This account does not own Minecraft Java", "Tài khoản này chưa sở hữu Minecraft Java"),
    ("login_app_denied", "Microsoft has not approved this Azure app for the Minecraft API", "Azure app chưa được Microsoft duyệt dùng Minecraft API"),
    ("login_failed", "Sign-in failed: {err}", "Đăng nhập thất bại: {err}"), ("login_no_xbox", "This Microsoft account has no Xbox profile", "Tài khoản Microsoft này chưa có hồ sơ Xbox"),
    ("login_child", "Child accounts must be added to a family group first", "Tài khoản trẻ em cần được thêm vào nhóm gia đình trước"),
    ("login_page_ok", "Signed in", "Đăng nhập xong"), ("login_page_err", "Sign-in failed", "Đăng nhập không thành công"), ("login_page_hint", "You can close this tab and return to Arch Client.", "Bạn có thể đóng tab này và quay lại Arch Client."),
    ("set_interface", "Interface", "Giao diện"), ("set_sound", "Interface sounds", "Âm thanh giao diện"), ("set_volume", "Volume", "Âm lượng"), ("set_glass", "Window opacity", "Độ đục của cửa sổ"),
    ("set_bg_anim", "Animated background", "Nền chuyển động"), ("set_translucent", "Transparent window", "Cửa sổ trong suốt"), ("tr_auto", "Automatic", "Tự động"), ("tr_on", "On", "Bật"), ("tr_off", "Off", "Tắt"),
    ("set_restart_hint", "Applies after restarting the launcher", "Áp dụng sau khi mở lại launcher"),
    ("set_security", "Security", "Bảo mật"), ("sec_hash", "Downloads are checked with SHA-1/SHA-512 and rejected on mismatch", "Mọi tệp tải về được kiểm tra SHA-1/SHA-512, sai là bị từ chối"),
    ("sec_tokens", "Sign-in tokens are encrypted on disk (XChaCha20-Poly1305)", "Token đăng nhập được mã hoá trên đĩa (XChaCha20-Poly1305)"),
    ("sec_archives", "Archives are extracted with path-traversal protection", "Giải nén có chặn đường dẫn thoát thư mục (zip-slip)"),
    ("sec_logs", "Access tokens are masked in logs", "Access token được che trong log"), ("btn_clear_cache", "Clear download cache", "Xoá cache tải về"), ("cache_cleared", "Cache cleared ({size})", "Đã xoá cache ({size})"),
    ("set_shortcut", "Shortcuts", "Shortcut"), ("sc_installed", "Installed in the application menu and on the desktop", "Đã cài trong menu ứng dụng và Desktop"), ("sc_missing", "No shortcuts yet", "Chưa có shortcut"),
    ("btn_sc_install", "Create shortcuts", "Tạo shortcut"), ("btn_sc_remove", "Remove shortcuts", "Gỡ shortcut"), ("saved", "Settings saved", "Đã lưu cài đặt"),
    // --- browser
    ("br_title", "Browse the web", "Duyệt web"), ("br_sub", "Opens in its own window with tabs, bookmarks, history and downloads.", "Mở trong cửa sổ riêng, có tab, dấu trang, lịch sử và tải xuống."),
    ("br_ph", "Search or enter an address", "Tìm kiếm hoặc nhập địa chỉ"), ("br_open", "Open", "Mở"), ("br_private", "Private window", "Cửa sổ riêng tư"),
    ("br_quick", "Quick links", "Liên kết nhanh"), ("br_bookmarks", "Bookmarks", "Dấu trang"), ("br_history", "Recent", "Gần đây"), ("br_none", "Nothing yet", "Chưa có gì"),
    ("br_privacy", "Privacy", "Quyền riêng tư"), ("br_search_engine", "Search engine", "Công cụ tìm kiếm"), ("br_https_only", "HTTPS-only mode", "Chỉ cho phép HTTPS"),
    ("br_https_only_d", "Warns before loading unencrypted pages", "Cảnh báo trước khi tải trang không mã hoá"), ("br_block", "Block trackers and ads", "Chặn trình theo dõi và quảng cáo"),
    ("br_block_d", "Uses a built-in domain list", "Dùng danh sách tên miền tích hợp"), ("br_clear_exit", "Clear data when the browser closes", "Xoá dữ liệu khi đóng trình duyệt"),
    ("br_clear_now", "Clear browsing data", "Xoá dữ liệu duyệt web"), ("br_cleared", "Browsing data cleared", "Đã xoá dữ liệu duyệt web"),
    ("br_missing", "The browser component was not found next to the launcher. The page opens in your default browser instead.", "Không thấy thành phần trình duyệt cạnh launcher. Trang sẽ mở bằng trình duyệt mặc định."),
    ("br_legacy", "Windows 7/8.1 needs the WebView2 runtime (version 109) for the built-in browser; otherwise your default browser is used.", "Windows 7/8.1 cần WebView2 runtime (bản 109) cho trình duyệt tích hợp; nếu không sẽ dùng trình duyệt mặc định."),
    ("br_started", "Browser opened", "Đã mở trình duyệt"),
    // --- notifications / log
    ("loader_ok", "{loader} installed", "Đã cài {loader}"), ("loader_failed", "Installing {loader} failed, see Console", "Cài {loader} thất bại, xem Console"),
    ("loader_unsupported", "{loader} does not support Minecraft {ver}", "{loader} chưa hỗ trợ Minecraft {ver}"), ("need_java", "No usable Java found", "Chưa có Java phù hợp"),
    ("game_started", "Game started", "Game đang chạy"), ("game_closed", "Game closed", "Game đã đóng"), ("game_crash", "Game exited with code {code}", "Game thoát với mã {code}"),
    ("busy_wait", "Another task is running, please wait", "Đang có tác vụ khác, đợi chút"), ("ver_changed", "Minecraft {ver} selected", "Đã chọn Minecraft {ver}"),
    ("low_ram_multi", "Only {avail} MB of RAM is free and a new game needs {need} MB; the system may freeze", "RAM trống chỉ còn {avail} MB, game mới cần {need} MB; máy có thể bị đơ"),
    ("offline_hint", "Offline: showing cached data", "Ngoại tuyến: đang hiện dữ liệu đã lưu"), ("copied", "Copied", "Đã sao chép"),
    ("already_running", "Arch Client is already running.", "Arch Client đang chạy rồi."), ("close", "Close", "Đóng"), ("minimize", "Minimize", "Thu nhỏ"), ("maximize", "Maximize", "Phóng to"),
    ("opengl_fail", "Could not start the graphics layer.", "Không khởi tạo được lớp đồ hoạ."),
];

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keys_unique_and_filled() {
        let mut seen = std::collections::HashSet::new();
        for (k, e, v) in TABLE { assert!(seen.insert(*k), "duplicate key {k}"); assert!(!e.is_empty() && !v.is_empty(), "{k} is empty"); }
    }
    #[test]
    fn placeholders_match() {
        let ph = |s: &str| { let mut v: Vec<String> = s.split('{').skip(1).filter_map(|x| x.split('}').next()).map(String::from).collect(); v.sort(); v };
        for (k, e, v) in TABLE { assert_eq!(ph(e), ph(v), "placeholders differ in {k}"); }
    }
    #[test]
    fn format() { assert_eq!(tf(Lang::Vi, "hero_title", &[("ver", "1.21.1")]), "Minecraft 1.21.1"); assert_eq!(t(Lang::En, "nope"), "?"); }
}
