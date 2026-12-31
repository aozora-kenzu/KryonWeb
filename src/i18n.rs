#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    En,
    Id,
    Es,
    Zh,
    Vi,
    Ru,
    Ja,
    Ko,
    De,
    Fr,
    Pt,
    Ar,
}

pub const ALL_LANGS: &[Lang] = &[
    Lang::En,
    Lang::Id,
    Lang::Es,
    Lang::Zh,
    Lang::Vi,
    Lang::Ru,
    Lang::Ja,
    Lang::Ko,
    Lang::De,
    Lang::Fr,
    Lang::Pt,
    Lang::Ar,
];

impl Lang {
    pub fn code(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::Id => "id",
            Lang::Es => "es",
            Lang::Zh => "zh",
            Lang::Vi => "vi",
            Lang::Ru => "ru",
            Lang::Ja => "ja",
            Lang::Ko => "ko",
            Lang::De => "de",
            Lang::Fr => "fr",
            Lang::Pt => "pt",
            Lang::Ar => "ar",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Lang::En => "EN",
            Lang::Id => "ID",
            Lang::Es => "ES",
            Lang::Zh => "ZH",
            Lang::Vi => "VI",
            Lang::Ru => "RU",
            Lang::Ja => "JA",
            Lang::Ko => "KO",
            Lang::De => "DE",
            Lang::Fr => "FR",
            Lang::Pt => "PT",
            Lang::Ar => "AR",
        }
    }

    /// BCP-47 locale untuk WebView2 `ICoreWebView2EnvironmentOptions::SetLanguage`.
    pub fn webview_locale(self) -> &'static str {
        match self {
            Lang::En => "en-US",
            Lang::Id => "id-ID",
            Lang::Es => "es-ES",
            Lang::Zh => "zh-CN",
            Lang::Vi => "vi-VN",
            Lang::Ru => "ru-RU",
            Lang::Ja => "ja-JP",
            Lang::Ko => "ko-KR",
            Lang::De => "de-DE",
            Lang::Fr => "fr-FR",
            Lang::Pt => "pt-BR",
            Lang::Ar => "ar-SA",
        }
    }

    pub fn from_code(code: &str) -> Self {
        match code.trim().to_ascii_lowercase().as_str() {
            "id" | "id-id" => Lang::Id,
            "es" | "es-es" => Lang::Es,
            "zh" | "zh-cn" => Lang::Zh,
            "vi" | "vi-vn" => Lang::Vi,
            "ru" | "ru-ru" => Lang::Ru,
            "ja" | "ja-jp" => Lang::Ja,
            "ko" | "ko-kr" => Lang::Ko,
            "de" | "de-de" => Lang::De,
            "fr" | "fr-fr" => Lang::Fr,
            "pt" | "pt-br" | "pt-pt" => Lang::Pt,
            "ar" | "ar-sa" => Lang::Ar,
            _ => Lang::En,
        }
    }

    pub fn is_rtl(self) -> bool {
        matches!(self, Lang::Ar)
    }

    fn index(self) -> usize {
        match self {
            Lang::En => 0,
            Lang::Id => 1,
            Lang::Es => 2,
            Lang::Zh => 3,
            Lang::Vi => 4,
            Lang::Ru => 5,
            Lang::Ja => 6,
            Lang::Ko => 7,
            Lang::De => 8,
            Lang::Fr => 9,
            Lang::Pt => 10,
            Lang::Ar => 11,
        }
    }
}

macro_rules! strings {
    ( $( $key:expr => [$en:expr, $id:expr, $es:expr, $zh:expr, $vi:expr, $ru:expr] ),* $(,)? ) => {
        #[cfg(test)]
        const ALL_KEYS: &[&str] = &[ $( $key ),* ];

        pub fn tr(lang: Lang, key: &str) -> &'static str {
            let i = lang.index();
            if i >= 6 {
                return crate::i18n_extra::tr_extra(i - 6, key);
            }
            match key {
                $( $key => [$en, $id, $es, $zh, $vi, $ru][i], )*
                _ => "",
            }
        }
    };
}

strings! {
    // Core / Shared
    "new_tab" => ["New Tab", "Tab Baru", "Nueva pestaña", "新标签页", "Thẻ mới", "Новая вкладка"],
    "private_tab" => ["Private Tab", "Tab Privat", "Pestaña privada", "隐私标签页", "Thẻ riêng tư", "Приватная вкладка"],
    "reopen_tab" => ["Reopen Closed Tab", "Buka Lagi Tab Tertutup", "Reabrir pestaña cerrada", "重新打开关闭的标签页", "Mở lại thẻ đã đóng", "Открыть закрытую вкладку"],
    "bookmarks" => ["Bookmarks", "Markah", "Marcadores", "书签", "Dấu trang", "Закладки"],
    "history" => ["History", "Riwayat", "Historial", "历史记录", "Lịch sử", "История"],
    "downloads" => ["Downloads", "Unduhan", "Descargas", "下载", "Tải xuống", "Загрузки"],
    "passwords" => ["Passwords", "Kata Sandi", "Contraseñas", "密码", "Mật khẩu", "Пароли"],
    "translate" => ["Translate", "Terjemahkan", "Traducir", "翻译", "Dịch", "Перевод"],
    "media" => ["Media", "Media", "Multimedia", "媒体", "Đa phương tiện", "Медиа"],
    "notes" => ["Notes", "Catatan", "Notas", "笔记", "Ghi chú", "Заметки"],
    "extensions" => ["Extensions", "Ekstensi", "Extensiones", "扩展", "Tiện ích", "Расширения"],
    "settings" => ["Settings", "Pengaturan", "Ajustes", "设置", "Cài đặt", "Настройки"],
    "adblock" => ["Ad & Tracker Blocker", "Pemblokir Iklan & Pelacak", "Bloqueador de anuncios", "广告与追踪拦截", "Chặn quảng cáo & theo dõi", "Блокировщик рекламы"],
    "cosmetic_adblock" => ["Cosmetic & Video Ad Shield", "Filter Kosmetik & Video", "Escudo cosmético y video", "页面与视频广告净化", "Lọc quảng cáo trang & video", "Косметический щит и видео"],
    "doh" => ["Encrypted DNS (DoH)", "DNS Terenkripsi (DoH)", "DNS cifrado (DoH)", "加密 DNS (DoH)", "DNS mã hóa (DoH)", "Шифрованный DNS (DoH)"],
    "vertical_tabs" => ["Vertical Tabs", "Tab Vertikal", "Pestañas verticales", "垂直标签页", "Thẻ dọc", "Вертикальные вкладки"],
    "bookmarks_bar" => ["Bookmarks Bar", "Baris Markah", "Barra de marcadores", "书签栏", "Thanh dấu trang", "Панель закладок"],
    "restore_session" => ["Restore Session", "Pulihkan Sesi", "Restaurar sesión", "恢复会话", "Khôi phục phiên", "Восстановить сессию"],
    "ember_timer" => ["Ember Private Timer", "Timer Tutup Tab Privat", "Temporizador privado", "隐私标签自动关闭", "Hẹn giờ đóng thẻ riêng tư", "Таймер приватных вкладок"],
    "search_engine" => ["Search Engine", "Mesin Pencari", "Motor de búsqueda", "搜索引擎", "Công cụ tìm kiếm", "Поисковая система"],
    "theme" => ["Theme", "Tema", "Tema", "主题", "Giao diện", "Тема"],
    "language" => ["Language", "Bahasa", "Idioma", "语言", "Ngôn ngữ", "Язык"],
    "extensions_enabled" => ["Enable Extensions", "Aktifkan Ekstensi", "Activar extensiones", "启用扩展", "Bật tiện ích", "Включить расширения"],
    "pause" => ["Pause", "Jeda", "Pausa", "暂停", "Tạm dừng", "Пауза"],
    "resume" => ["Resume", "Lanjut", "Reanudar", "继续", "Tiếp tục", "Продолжить"],
    "retry" => ["Retry", "Ulangi", "Reintentar", "重试", "Thử lại", "Повтор"],
    "ok" => ["OK", "OK", "Aceptar", "确定", "OK", "ОК"],
    "cancel" => ["Cancel", "Batal", "Cancelar", "取消", "Hủy", "Отмена"],
    "open" => ["Open", "Buka", "Abrir", "打开", "Mở", "Открыть"],
    "folder" => ["Folder", "Folder", "Carpeta", "文件夹", "Thư mục", "Папка"],
    "copy" => ["Copy", "Salin", "Copiar", "复制", "Sao chép", "Копировать"],
    "autofill" => ["Autofill", "Isi Otomatis", "Autocompletar", "自动填充", "Tự điền", "Автозаполнение"],
    "import_csv" => ["Import CSV", "Impor CSV", "Importar CSV", "导入 CSV", "Nhập CSV", "Импорт CSV"],
    "add_new" => ["+ Add", "+ Tambah", "+ Añadir", "+ 添加", "+ Thêm", "+ Добавить"],
    "delete" => ["Del", "Hapus", "Borrar", "删除", "Xóa", "Удал."],
    "clear_all" => ["Clear All", "Hapus Semua", "Borrar todo", "全部清除", "Xóa hết", "Очистить"],
    "translate_page" => ["Translate Page", "Terjemahkan Halaman", "Traducir página", "翻译网页", "Dịch trang", "Перевести страницу"],
    "restore_original" => ["Restore Original", "Kembalikan Asli", "Restaurar original", "恢复原文", "Khôi phục gốc", "Исходный текст"],
    "quick_translate" => ["Quick Translate Selection", "Terjemah Teks Terpilih", "Traducir selección", "快速翻译选中文本", "Dịch nhanh vùng chọn", "Перевести выделение"],
    "install_store" => ["Install Web Store", "Pasang dari Store", "Instalar desde Store", "从商店安装", "Cài từ Store", "Из Web Store"],
    "install_crx" => ["Install .CRX", "Pasang .CRX", "Instalar .CRX", "安装 .CRX", "Cài .CRX", "Уст. .CRX"],
    "installing" => ["Installing...", "Memasang...", "Instalando...", "安装中...", "Đang cài...", "Установка..."],
    "enable" => ["On", "Aktif", "Act.", "开", "Bật", "Вкл"],
    "disable" => ["Off", "Mati", "Des.", "关", "Tắt", "Выкл"],
    "remove" => ["Remove", "Hapus", "Quitar", "移除", "Gỡ", "Удалить"],
    "play_pause" => ["Play / Pause", "Putar / Jeda", "Reprod. / Pausa", "播放 / 暂停", "Phát / Dừng", "Пуск / Пауза"],
    "mute_toggle" => ["Mute / Unmute", "Bisukan / Suara", "Silenciar / Activar", "静音 / 取消静音", "Tắt / Bật tiếng", "Звук вкл/выкл"],
    "pip_toggle" => ["Picture-in-Picture", "Picture-in-Picture", "Imagen en imagen", "画中画", "Hình trong hình", "Картинка в картинке"],
    "search_placeholder" => ["Search or enter a web address...", "Cari atau ketik alamat situs...", "Busca o introduce una dirección...", "搜索或输入网址...", "Tìm kiếm hoặc nhập địa chỉ...", "Поиск или адрес сайта..."],
    "devtools" => ["Developer Tools", "Alat Pengembang", "Herramientas de dev", "开发者工具", "Công cụ nhà phát triển", "Инструменты разраб."],
    "data_folder" => ["Open Data Folder", "Buka Folder Data", "Abrir carpeta de datos", "打开数据文件夹", "Mở thư mục dữ liệu", "Папка данных"],
    "about" => ["About KryonWeb", "Tentang KryonWeb", "Acerca de KryonWeb", "关于 KryonWeb", "Giới thiệu KryonWeb", "О KryonWeb"],
    "exit" => ["Exit", "Keluar", "Salir", "退出", "Thoát", "Выход"],
    "restart_hint" => ["DNS & Extensions changes apply on new tabs or restart.", "Perubahan DNS & Ekstensi berlaku penuh saat restart.", "DNS y extensiones se aplican al reiniciar.", "DNS 与扩展设置将在重启后完全生效。", "DNS và tiện ích áp dụng đầy đủ khi khởi động lại.", "Изменения DNS и расширений после перезапуска."],
    "empty" => ["Nothing here yet.", "Belum ada data.", "Nada por aquí aún.", "暂无内容。", "Chưa có mục nào.", "Пока пусто."],

    // Extensions Page
    "installed_word" => ["installed", "terpasang", "instaladas", "已安装", "đã cài", "установлено"],
    "load_crx" => ["Load .crx", "Muat .crx", "Cargar .crx", "加载 .crx", "Tải .crx", "Загрузить .crx"],
    "load_folder" => ["Load folder", "Muat folder", "Cargar carpeta", "加载文件夹", "Tải thư mục", "Открыть папку"],
    "no_extensions_title" => ["No extensions installed yet", "Belum ada ekstensi terpasang", "Aún no hay extensiones instaladas", "尚未安装任何扩展", "Chưa cài tiện ích nào", "Расширения еще не установлены"],
    "no_extensions_desc" => ["Install a local .crx file, load an unpacked folder, or open Chrome Web Store.", "Pasang file .crx lokal, muat folder unpacked, atau buka Chrome Web Store.", "Instala un archivo .crx local, carga una carpeta o abre Chrome Web Store.", "安装本地 .crx 文件、加载已解压的文件夹或打开 Chrome 应用商店。", "Cài tệp .crx cục bộ, tải thư mục giải nén hoặc mở Chrome Web Store.", "Установите локальный .crx, загрузите папку или откройте Chrome Web Store."],

    // Settings Sidebar & Section Headers
    "search_settings" => ["Search settings", "Cari pengaturan", "Buscar ajustes", "搜索设置", "Tìm cài đặt", "Поиск настроек"],
    "grp_everyday" => ["Everyday", "Harian", "Diario", "常规使用", "Hàng ngày", "Основные"],
    "grp_protection" => ["Protection", "Perlindungan", "Protección", "安全防护", "Bảo vệ", "Защита"],
    "grp_more" => ["More", "Lainnya", "Más", "更多", "Thêm", "Дополнительно"],
    "sec_general" => ["General", "Umum", "General", "常规", "Chung", "Общие"],
    "sec_general_sub" => ["Language, search, and default browser", "Bahasa, pencarian, dan browser default", "Idioma, búsqueda y navegador predeterminado", "语言、搜索与默认浏览器", "Ngôn ngữ, tìm kiếm và trình duyệt mặc định", "Язык, поиск и браузер по умолчанию"],
    "sec_appearance" => ["Appearance", "Tampilan", "Apariencia", "外观", "Giao diện", "Внешний вид"],
    "sec_appearance_sub" => ["Theme, wallpaper, and window layout", "Tema, wallpaper, dan tata letak jendela", "Tema, fondo y diseño de ventana", "主题、壁纸和窗口布局", "Chủ đề, hình nền và bố cục cửa sổ", "Тема, обои и макет окна"],
    "sec_tabs" => ["Tabs", "Tab", "Pestañas", "标签页", "Thẻ", "Вкладки"],
    "sec_tabs_sub" => ["Tab layout, sleeping tabs, and Ember tabs", "Tata letak tab, tab tidur, dan tab Ember", "Diseño, pestañas inactivas y pestañas Ember", "标签页布局、休眠标签与 Ember 标签", "Bố cục thẻ, thẻ ngủ và thẻ Ember", "Макет, спящие вкладки и вкладки Ember"],
    "sec_downloads_sub" => ["Where files are saved", "Lokasi penyimpanan file unduhan", "Dónde se guardan los archivos", "文件保存位置", "Nơi lưu tệp tải xuống", "Куда сохраняются файлы"],
    "sec_privacy" => ["Privacy", "Privasi", "Privacidad", "隐私", "Quyền riêng tư", "Приватность"],
    "sec_privacy_sub" => ["Ads, trackers, and traces", "Iklan, pelacak, dan jejak penjelajahan", "Anuncios, rastreadores y rastros", "广告、追踪器与浏览痕迹", "Quảng cáo, trình theo dõi và dấu vết", "Реклама, трекеры и следы"],
    "sec_dns_sub" => ["The address server KryonWeb uses", "Server alamat DNS yang digunakan KryonWeb", "El servidor DNS que usa KryonWeb", "KryonWeb 使用的域名解析服务器", "Máy chủ DNS mà KryonWeb sử dụng", "DNS-сервер, используемый KryonWeb"],
    "sec_performance" => ["Performance", "Performa", "Rendimiento", "性能", "Hiệu suất", "Производительность"],
    "sec_performance_sub" => ["Memory, cache, and acceleration", "Memori, cache, dan akselerasi perangkat keras", "Memoria, caché y aceleración", "内存、缓存与硬件加速", "Bộ nhớ, bộ đệm và tăng tốc", "Память, кэш и ускорение"],
    "sec_shortcuts" => ["Shortcuts", "Pintasan", "Atajos", "快捷键", "Phím tắt", "Горячие клавиши"],
    "sec_shortcuts_sub" => ["Keyboard commands for faster browsing", "Pintasan keyboard untuk browsing lebih cepat", "Comandos de teclado para navegar más rápido", "加速浏览的键盘快捷键", "Phím tắt bàn phím để duyệt web nhanh hơn", "Сочетания клавиш для быстрой работы"],
    "sec_account_data" => ["Account and data", "Akun dan data", "Cuenta y datos", "账号与数据", "Tài khoản và dữ liệu", "Аккаунт и данные"],
    "sec_account_data_sub" => ["Local profile, vault, and storage", "Profil lokal, brankas sandi, dan penyimpanan", "Perfil local, bóveda y almacenamiento", "本地配置、密码库与存储", "Hồ sơ cục bộ, kho mật khẩu và lưu trữ", "Профиль, хранилище паролей и данные"],
    "sec_about" => ["About", "Tentang", "Acerca de", "关于", "Giới thiệu", "О программе"],
    "sec_about_sub" => ["KryonWeb version and engine information", "Versi KryonWeb dan informasi mesin web", "Versión de KryonWeb e información del motor", "KryonWeb 版本与内核信息", "Phiên bản KryonWeb và thông tin nhân trình duyệt", "Версия KryonWeb и сведения о движке"],

    // Settings: General
    "lang_desc" => ["Websites follow after KryonWeb restarts", "Bahasa situs web mengikuti setelah KryonWeb dimulai ulang", "Los sitios web se actualizan al reiniciar KryonWeb", "网站语言将在重启 KryonWeb 后生效", "Ngôn ngữ trang web sẽ áp dụng sau khi khởi động lại", "Язык сайтов обновится после перезапуска KryonWeb"],
    "default_browser" => ["Default browser", "Browser default", "Navegador predeterminado", "默认浏览器", "Trình duyệt mặc định", "Браузер по умолчанию"],
    "default_browser_desc" => ["Registers KryonWeb and opens Windows settings to set as default", "Mendaftarkan KryonWeb dan membuka pengaturan Windows untuk memilihnya", "Registra KryonWeb y abre los ajustes de Windows para elegirlo", "注册 KryonWeb 并打开 Windows 设置以设为默认", "Đăng ký KryonWeb và mở cài đặt Windows để đặt mặc định", "Регистрирует KryonWeb и открывает настройки Windows"],
    "default_browser_is_default" => ["KryonWeb is your default browser", "KryonWeb sudah menjadi browser default Anda", "KryonWeb ya es tu navegador predeterminado", "KryonWeb 已是你的默认浏览器", "KryonWeb đã là trình duyệt mặc định của bạn", "KryonWeb уже выбран браузером по умолчанию"],
    "default_browser_registered" => ["Registered in Windows — click Make default to select KryonWeb", "Terdaftar di Windows — klik Jadikan default untuk memilih KryonWeb", "Registrado en Windows — pulsa Predeterminar para elegir KryonWeb", "已在 Windows 中注册 — 点击“设为默认”进行选择", "Đã đăng ký với Windows — bấm Đặt mặc định để chọn KryonWeb", "Зарегистрирован в Windows — нажмите «Сделать основным»"],
    "make_default" => ["Make default", "Jadikan default", "Predeterminar", "设为默认", "Đặt mặc định", "Сделать основным"],
    "win_settings_btn" => ["Windows settings", "Pengaturan Windows", "Ajustes Windows", "Windows 设置", "Cài đặt Windows", "Настройки Windows"],
    "unregister_btn" => ["Unregister", "Hapus daftar", "Anular registro", "取消注册", "Hủy đăng ký", "Убрать запись"],
    "search_heading" => ["Search", "Pencarian", "Búsqueda", "搜索", "Tìm kiếm", "Поиск"],
    "search_engine_desc" => ["Used when what you type is not an address", "Dipakai saat yang diketik bukan alamat situs", "Se usa cuando lo que escribes no es una dirección", "输入内容不是网址时使用", "Dùng khi nội dung bạn nhập không phải địa chỉ web", "Используется, когда введён не адрес сайта"],
    "custom_search_engines" => ["Your own search engines", "Mesin pencari kustom", "Tus propios buscadores", "自定义搜索引擎", "Công cụ tìm kiếm của riêng bạn", "Свои поисковые системы"],
    "custom_search_engines_desc" => ["For example SearXNG or Kagi, by search address", "Misalnya SearXNG atau Kagi dengan alamat pencarian", "Por ejemplo SearXNG o Kagi mediante su URL", "例如 SearXNG 或 Kagi（通过搜索地址）", "Ví dụ SearXNG hoặc Kagi theo địa chỉ tìm kiếm", "Например SearXNG или Kagi по адресу поиска"],
    "add_btn" => ["Add", "Tambah", "Añadir", "添加", "Thêm", "Добавить"],
    "active_btn" => ["Active", "Aktif", "Activo", "当前", "Đang dùng", "Активно"],
    "use_btn" => ["Use", "Pakai", "Usar", "使用", "Dùng", "Выбрать"],
    "autocomplete_addr" => ["Complete addresses while typing", "Lengkapi alamat saat mengetik", "Autocompletar direcciones al escribir", "输入时自动补全网址", "Tự hoàn thành địa chỉ khi gõ", "Автодополнение адресов при вводе"],
    "autocomplete_addr_desc" => ["From your bookmarks and sites you visited, then press Enter", "Dari markah dan situs yang pernah dikunjungi, lalu tekan Enter", "Desde tus marcadores e historial; luego pulsa Enter", "来自书签和访问过的网站，按 Enter 确认", "Từ dấu trang và trang đã truy cập, sau đó nhấn Enter", "Из закладок и истории посещений, затем нажмите Enter"],

    // Settings: Appearance
    "wallpaper" => ["Wallpaper", "Wallpaper", "Fondo de pantalla", "壁纸", "Hình nền", "Обои"],
    "custom_image" => ["Custom Image", "Gambar Kustom", "Imagen propia", "自定义图片", "Ảnh tùy chỉnh", "Своё изображение"],
    "show_all" => ["Show all", "Lihat semua", "Ver todo", "显示全部", "Xem tất cả", "Показать все"],
    "show_less" => ["Show less", "Ringkas", "Ver menos", "收起", "Thu gọn", "Свернуть"],
    "choose_image" => ["Choose image", "Pilih gambar", "Elegir imagen", "选择图片", "Chọn ảnh", "Выбрать фото"],
    "living_wallpaper" => ["Living Wallpaper", "Wallpaper Dinamis", "Fondo dinámico", "动态壁纸", "Hình nền động", "Живые обои"],
    "living_wallpaper_desc" => ["Glow intensifies subtly as memory rises", "Pendaran cahaya menguat halus saat penggunaan memori naik", "El brillo se intensifica sutilmente al subir la memoria", "随着内存占用升高，光晕会柔和增强", "Ánh sáng tăng nhẹ khi mức bộ nhớ tăng", "Свечение мягко усиливается с ростом памяти"],
    "window_heading" => ["Window", "Jendela", "Ventana", "窗口", "Cửa sổ", "Окно"],
    "color_mode" => ["Color mode", "Mode warna", "Modo de color", "配色模式", "Chế độ màu", "Цветовой режим"],
    "color_mode_desc" => ["Automatic follows Windows. AMOLED uses pure black", "Otomatis mengikuti Windows. AMOLED memakai hitam pekat", "Automático sigue a Windows. AMOLED usa negro puro", "自动跟随 Windows，AMOLED 使用纯黑背景", "Tự động theo Windows. AMOLED dùng nền đen thuần", "Авто следует за Windows. AMOLED — чистый чёрный"],
    "mode_automatic" => ["Automatic", "Otomatis", "Automático", "自动", "Tự động", "Авто"],
    "mode_dark" => ["Dark", "Gelap", "Oscuro", "深色", "Tối", "Тёмная"],
    "mode_light" => ["Light", "Terang", "Claro", "浅色", "Sáng", "Светлая"],
    "interface_size" => ["Interface size", "Ukuran antarmuka", "Tamaño de interfaz", "界面缩放", "Cỡ giao diện", "Масштаб интерфейса"],
    "interface_size_desc" => ["Tabs, toolbar, and menus. Web pages are not affected", "Tab, bilah alat, dan menu. Halaman web tidak terpengaruh", "Pestañas, barra y menús. No afecta a las páginas web", "仅影响标签栏、工具栏和菜单，不影响网页内容", "Thẻ, thanh công cụ và menu. Không ảnh hưởng trang web", "Вкладки, панели и меню. Веб-страницы не меняются"],
    "compact_layout" => ["Compact layout", "Tata letak ringkas", "Diseño compacto", "紧凑布局", "Bố cục gọn", "Компактный вид"],
    "compact_layout_desc" => ["Shorter tab bar and toolbar, more room for the page", "Bilah tab dan toolbar lebih tipis agar halaman lebih luas", "Barras más delgadas para dar más espacio a la página", "更窄的标签栏和工具栏，留出更多网页空间", "Thanh thẻ và công cụ gọn hơn, rộng chỗ cho trang", "Узкие панели, больше места для веб-страницы"],
    "darken_websites" => ["Darken websites", "Gelapkan situs web", "Oscurecer sitios web", "网页强制深色", "Làm tối trang web", "Тёмная тема для сайтов"],
    "darken_websites_desc" => ["Sites without a dark mode turn dark while KryonWeb is dark", "Situs tanpa mode gelap diubah gelap saat KryonWeb gelap", "Los sitios sin modo oscuro se oscurecen con KryonWeb", "KryonWeb 为深色模式时自动将无深色模式的网页变暗", "Trang không có chế độ tối sẽ tối đi khi KryonWeb tối", "Сайты без тёмной темы темнеют вместе с KryonWeb"],
    "start_page" => ["Start page", "Halaman awal", "Página de inicio", "起始页", "Trang bắt đầu", "Стартовая страница"],
    "start_page_desc" => ["Choose what to show: clock, greeting, bookmarks, and buttons", "Pilih elemen yang tampil: jam, sapaan, markah, dan tombol", "Elige qué mostrar: reloj, saludo, marcadores y botones", "选择显示内容：时钟、问候语、书签与按钮", "Chọn nội dung hiển thị: đồng hồ, lời chào, dấu trang, nút", "Выберите элементы: часы, приветствие, закладки и кнопки"],
    "customize" => ["Customize", "Sesuaikan", "Personalizar", "自定义", "Tùy chỉnh", "Настроить"],
    "bookmarks_bar_desc" => ["Your bookmarks below the address bar", "Markah Anda ditampilkan di bawah bilah alamat", "Tus marcadores debajo de la barra de direcciones", "在地址栏下方显示你的书签", "Hiển thị dấu trang ngay dưới thanh địa chỉ", "Ваши закладки под адресной строкой"],
    "bookmarks_bar_newtab" => ["Bookmarks bar only on new tab", "Baris markah hanya di tab baru", "Barra de marcadores solo en nueva pestaña", "仅在新标签页显示书签栏", "Chỉ hiện thanh dấu trang ở thẻ mới", "Панель закладок только на новой вкладке"],
    "bookmarks_bar_newtab_desc" => ["Show on new tabs and hide when a website opens", "Tampil di tab baru dan tersembunyi saat membuka situs", "Se muestra en pestañas nuevas y se oculta al navegar", "在新标签页显示，打开网站后自动隐藏", "Hiện ở thẻ mới và ẩn khi mở trang web", "Показывать на новой вкладке и скрывать на сайтах"],
    "bookmarks_bar_icons" => ["Bookmarks bar icons only", "Baris markah hanya ikon", "Solo iconos en barra de marcadores", "书签栏仅显示图标", "Thanh dấu trang chỉ hiện biểu tượng", "Только значки на панели закладок"],
    "bookmarks_bar_icons_desc" => ["Show compact icons without titles so more fit", "Tampilkan ikon ringkas tanpa teks agar muat lebih banyak", "Muestra iconos compactos sin título para que quepan más", "隐藏标题仅显示紧凑图标，容纳更多书签", "Hiện biểu tượng gọn không chữ để chứa nhiều hơn", "Компактные значки без подписей — поместится больше"],
    "toolbar_buttons" => ["Toolbar buttons", "Tombol bilah alat", "Botones de la barra", "工具栏按钮", "Nút thanh công cụ", "Кнопки панели инструментов"],
    "toolbar_buttons_desc" => ["Choose which buttons appear in the address toolbar", "Pilih tombol mana saja yang tampil di bilah alamat", "Elige qué botones aparecen en la barra de direcciones", "选择显示在地址工具栏中的按钮", "Chọn các nút hiển thị trên thanh địa chỉ", "Выберите кнопки для отображения на адресной панели"],
    "tb_forward" => ["Forward", "Maju", "Adelante", "前进", "Tiến", "Вперёд"],
    "tb_reload" => ["Reload", "Muat ulang", "Recargar", "刷新", "Tải lại", "Обновить"],
    "tb_home" => ["Home", "Beranda", "Inicio", "主页", "Trang chủ", "Домой"],
    "tb_bookmark" => ["Bookmark", "Markah", "Marcador", "书签", "Dấu trang", "Закладка"],
    "tb_copy_addr" => ["Copy address", "Salin alamat", "Copiar dirección", "复制网址", "Sao chép địa chỉ", "Копировать URL"],
    "tb_memory" => ["Memory", "Memori", "Memoria", "内存", "Bộ nhớ", "Память"],
    "force_smooth_anim" => ["Force smooth animations", "Paksa animasi halus", "Forzar animaciones fluidas", "强制平滑动画", "Ép hoạt ảnh mượt mà", "Принудительно плавные анимации"],
    "force_smooth_anim_desc" => ["Keep animations smooth even when Windows disables animation effects", "Tetap tampilkan animasi mulus meski efek animasi Windows dimatikan", "Mantiene animaciones fluidas aunque Windows las desactive", "即使 Windows 关闭了动画效果也保持平滑动画", "Giữ hoạt ảnh mượt dù Windows tắt hiệu ứng động", "Плавная анимация даже при отключённых эффектах Windows"],
    "reduced_motion" => ["Reduced motion", "Kurangi gerakan", "Reducir movimiento", "减弱动态效果", "Giảm chuyển động", "Уменьшить анимацию"],
    "reduced_motion_desc" => ["Minimize page animations and transitions (mutually exclusive)", "Minimalkan animasi dan transisi halaman (saling meniadakan)", "Minimiza animaciones y transiciones de páginas", "减少网页动画与过渡效果（与平滑动画互斥）", "Giảm thiểu hoạt ảnh và chuyển cảnh trên trang", "Минимизировать анимации и переходы на страницах"],

    // Settings: Tabs
    "tab_layout" => ["Tab layout", "Tata letak tab", "Diseño de pestañas", "标签页布局", "Bố cục thẻ", "Расположение вкладок"],
    "tab_layout_desc" => ["Safari unified bar, classic horizontal strip, or collapsible vertical rail", "Bilah terpadu Safari, tab horizontal klasik, atau panel vertikal", "Barra unificada Safari, tira horizontal o panel vertical", "Safari 一体栏、经典横向标签或可折叠竖向侧栏", "Thanh hợp nhất Safari, dải ngang cổ điển hoặc thanh dọc", "Единая панель Safari, классическая полоса или вертикальная"],
    "layout_horizontal" => ["Horizontal", "Horizontal", "Horizontal", "横向", "Ngang", "Горизонтально"],
    "layout_vertical" => ["Vertical", "Vertikal", "Vertical", "竖向", "Dọc", "Вертикально"],
    "vtab_panel_mode" => ["Vertical tab panel mode", "Mode panel tab vertikal", "Modo de panel vertical", "竖向标签栏模式", "Chế độ thanh thẻ dọc", "Режим вертикальных вкладок"],
    "vtab_panel_mode_desc" => ["Keep expanded, expand on hover, or show circular icons only", "Selalu terbuka, buka saat hover, atau tampilkan ikon saja", "Siempre abierto, al pasar el cursor o solo iconos", "始终展开、悬停展开或仅显示圆形图标", "Luôn mở, mở khi di chuột hoặc chỉ hiện biểu tượng", "Всегда открыто, по наведению или только значки"],
    "vtab_always" => ["Always open", "Selalu buka", "Siempre abierto", "始终展开", "Luôn mở", "Всегда открыто"],
    "vtab_hover" => ["On hover", "Saat hover", "Al pasar", "悬停展开", "Khi di chuột", "По наведению"],
    "vtab_icons" => ["Icons only", "Ikon saja", "Solo iconos", "仅图标", "Chỉ biểu tượng", "Только значки"],
    "restore_tabs_open" => ["Restore tabs when KryonWeb opens", "Pulihkan tab saat KryonWeb dibuka", "Restaurar pestañas al abrir KryonWeb", "启动 KryonWeb 时恢复标签页", "Khôi phục thẻ khi mở KryonWeb", "Восстанавливать вкладки при запуске"],
    "restore_tabs_open_desc" => ["Pages load only when you click their tab", "Halaman baru dimuat saat tabnya diklik", "Las páginas solo se cargan al hacer clic en su pestaña", "仅在点击标签页时才加载页面", "Trang chỉ tải khi bạn bấm vào thẻ", "Страницы загружаются только при клике на вкладку"],
    "sleeping_tabs" => ["Sleeping tabs", "Tab tidur", "Pestañas inactivas", "休眠标签页", "Thẻ ngủ", "Спящие вкладки"],
    "put_tabs_sleep" => ["Put tabs to sleep", "Tidurkan tab setelah", "Dormir pestañas tras", "标签页休眠延迟", "Cho thẻ ngủ sau", "Усыплять вкладки через"],
    "put_tabs_sleep_desc" => ["Except tabs with sound or downloads", "Kecuali tab yang memutar suara atau mengunduh", "Excepto pestañas con audio o descargas", "正在播放音频或下载的标签页除外", "Trừ các thẻ đang phát âm thanh hoặc tải xuống", "Кроме вкладок со звуком или загрузками"],
    "unload_memory" => ["Unload from memory", "Keluarkan dari memori", "Descargar de memoria", "从内存中卸载", "Giải phóng khỏi bộ nhớ", "Выгружать из памяти"],
    "unload_memory_desc" => ["Saves the most, but form input is lost", "Paling hemat RAM, namun isian formulir akan hilang", "Ahorra más RAM, pero se pierden los formularios", "最省内存，但未提交的表单内容会丢失", "Tiết kiệm RAM nhất nhưng sẽ mất dữ liệu biểu mẫu", "Максимальная экономия ОЗУ, но данные форм теряются"],
    "never" => ["Never", "Tidak pernah", "Nunca", "从不", "Không bao giờ", "Никогда"],
    "unit_s" => ["s", "dtk", "s", "秒", "giây", "с"],
    "unit_min" => ["min", "mnt", "min", "分钟", "phút", "мин"],
    "unit_1hour" => ["1 hour", "1 jam", "1 hora", "1 小时", "1 giờ", "1 час"],
    "douse" => ["Douse", "Tidurkan", "Dormir ahora", "立即休眠", "Cho ngủ ngay", "Усыпить все"],
    "douse_desc" => ["Put every other tab to sleep now, without closing it", "Tidurkan semua tab lain sekarang tanpa menutupnya", "Duerme el resto de pestañas ahora sin cerrarlas", "立即休眠其他所有标签页而不关闭它们", "Cho mọi thẻ khác ngủ ngay mà không đóng", "Усыпить все остальные вкладки без закрытия"],
    "never_sleep_sites" => ["Never put these sites to sleep", "Jangan pernah tidurkan situs ini", "Nunca dormir estos sitios", "永不休眠的网站", "Không bao giờ cho các trang này ngủ", "Никогда не усыплять эти сайты"],
    "never_sleep_sites_desc" => ["Music, chat, or dashboards stay active in the background", "Musik, chat, atau dashboard tetap aktif di latar belakang", "Música, chats o paneles siguen activos en segundo plano", "音乐、聊天或仪表盘将在后台保持活跃", "Nhạc, trò chuyện hoặc bảng điều khiển luôn chạy nền", "Музыка, чаты и панели останутся активными в фоне"],
    "never_sleep_empty" => ["No sites excluded yet (e.g. spotify.com, web.whatsapp.com)", "Belum ada situs dikecualikan (mis. spotify.com, web.whatsapp.com)", "Sin sitios excluidos aún (ej. spotify.com, web.whatsapp.com)", "尚无例外网站（如 spotify.com、web.whatsapp.com）", "Chưa có trang ngoại lệ (vd. spotify.com, web.whatsapp.com)", "Исключений пока нет (напр. spotify.com, web.whatsapp.com)"],
    "ember_tab" => ["Ember tab", "Tab Ember", "Pestaña Ember", "Ember 隐私标签", "Thẻ Ember", "Вкладка Ember"],
    "ember_burn_time" => ["Ember tab: burn time", "Tab Ember: waktu hangus", "Pestaña Ember: tiempo", "Ember 标签销毁时长", "Thẻ Ember: thời gian tự hủy", "Вкладка Ember: таймер"],
    "ember_burn_desc" => ["A private tab that closes itself", "Tab privat yang otomatis menutup sendiri", "Una pestaña privada que se cierra sola", "闲置后自动关闭的隐私标签页", "Thẻ riêng tư tự động đóng khi không dùng", "Приватная вкладка, которая закрывается сама"],
    "open_ember_tab" => ["Open an Ember tab", "Buka tab Ember", "Abrir pestaña Ember", "打开 Ember 标签页", "Mở thẻ Ember", "Открыть вкладку Ember"],
    "open_ember_tab_desc" => ["History and cookies burn with it. Ctrl+Shift+E", "Riwayat dan cookie ikut terhapus bersamanya. Ctrl+Shift+E", "Historial y cookies se borran al cerrarla. Ctrl+Shift+E", "历史记录与 Cookie 会随之清除。Ctrl+Shift+E", "Lịch sử và cookie sẽ bị xóa kèm theo. Ctrl+Shift+E", "История и cookie удаляются вместе с ней. Ctrl+Shift+E"],
    "light_it" => ["Light it", "Nyalakan", "Abrir", "开启", "Mở ngay", "Зажечь"],

    // Settings: Downloads
    "download_folder" => ["Download folder", "Folder unduhan", "Carpeta de descargas", "下载文件夹", "Thư mục tải xuống", "Папка загрузок"],
    "change_btn" => ["Change", "Ubah", "Cambiar", "更改", "Đổi", "Изменить"],
    "ask_download_loc" => ["Ask where to save each file", "Tanyakan lokasi simpan tiap file", "Preguntar dónde guardar cada archivo", "下载前询问每个文件的保存位置", "Hỏi nơi lưu trước mỗi lần tải", "Спрашивать, куда сохранять каждый файл"],
    "ask_download_loc_desc" => ["Choose the folder and file name before the download starts", "Pilih folder dan nama file sebelum unduhan dimulai", "Elige carpeta y nombre antes de iniciar la descarga", "在开始下载前选择文件夹和文件名", "Chọn thư mục và tên tệp trước khi bắt đầu tải", "Выбор папки и имени файла перед началом загрузки"],

    // Settings: Privacy
    "block_ads_trackers" => ["Block ads and trackers", "Blokir iklan dan pelacak", "Bloquear anuncios y rastreadores", "拦截广告与追踪器", "Chặn quảng cáo và trình theo dõi", "Блокировать рекламу и трекеры"],
    "requests_blocked_mid" => ["requests blocked since KryonWeb opened", "permintaan diblokir sejak KryonWeb dibuka", "solicitudes bloqueadas desde el inicio", "次请求在本次启动后被拦截", "yêu cầu đã chặn từ khi mở KryonWeb", "запросов заблокировано с запуска"],
    "rules_word" => ["rules", "aturan", "reglas", "条规则", "quy tắc", "правил"],
    "easylist_lbl" => ["EasyList (Ad Blocking)", "EasyList (Blokir Iklan)", "EasyList (Anuncios)", "EasyList（广告拦截）", "EasyList (Chặn quảng cáo)", "EasyList (Реклама)"],
    "easylist_desc" => ["Block web ads and sponsored banners via MV3 declarativeNetRequest", "Blokir iklan web dan banner sponsor via MV3 declarativeNetRequest", "Bloquea anuncios web mediante MV3 declarativeNetRequest", "通过 MV3 declarativeNetRequest 拦截网页广告和横幅", "Chặn quảng cáo web qua MV3 declarativeNetRequest", "Блокировка рекламы через MV3 declarativeNetRequest"],
    "easyprivacy_lbl" => ["EasyPrivacy (Tracker Blocking)", "EasyPrivacy (Blokir Pelacak)", "EasyPrivacy (Rastreadores)", "EasyPrivacy（追踪拦截）", "EasyPrivacy (Chặn theo dõi)", "EasyPrivacy (Трекеры)"],
    "easyprivacy_desc" => ["Block analytics scripts, tracking pixels, and telemetry beacons", "Blokir skrip analitik, piksel pelacak, dan telemetri", "Bloquea analíticas, píxeles de seguimiento y telemetría", "拦截分析脚本、追踪像素和遥测信标", "Chặn tập lệnh phân tích, pixel theo dõi và telemetry", "Блокировка аналитики, пикселей и телеметрии"],
    "filter_lists_lbl" => ["Filter Lists (ads.json & hide.css)", "Daftar Filter (ads.json & hide.css)", "Listas de filtros (ads.json y hide.css)", "过滤规则列表（ads.json 与 hide.css）", "Danh sách bộ lọc (ads.json & hide.css)", "Списки фильтров (ads.json и hide.css)"],
    "update_filters_btn" => ["Update Now", "Perbarui", "Actualizar", "立即更新", "Cập nhật", "Обновить"],
    "updating_filters_btn" => ["Updating...", "Memperbarui...", "Actualizando...", "更新中...", "Đang cập nhật...", "Обновление..."],
    "https_first_lbl" => ["HTTPS-First mode", "Mode HTTPS-First", "Modo HTTPS-First", "HTTPS 优先模式", "Chế độ ưu tiên HTTPS", "Режим HTTPS-First"],
    "https_first_desc" => ["Automatically upgrade HTTP sites to HTTPS with fallback if unavailable", "Otomatis tingkatkan situs HTTP ke HTTPS dengan fallback bila tidak tersedia", "Actualiza sitios HTTP a HTTPS con respaldo si no está disponible", "自动将 HTTP 网站升级为 HTTPS，不可用时自动回退", "Tự động nâng cấp trang HTTP lên HTTPS và quay lại nếu lỗi", "Автоматически переводить сайты HTTP на HTTPS с откатом при ошибке"],
    "anti_adblock_lbl" => ["Dismiss anti-adblock overlays", "Tutup layar anti-adblock", "Ocultar avisos anti-bloqueo", "关闭反广告拦截弹窗", "Ẩn thông báo chống chặn quảng cáo", "Скрывать окна анти-адблока"],
    "anti_adblock_desc" => ["Hide adblock-wall popups and restore page scrolling", "Sembunyikan popup dinding adblock dan pulihkan gulir halaman", "Oculta muros anti-bloqueo y restaura el desplazamiento", "隐藏反广告拦截遮罩并恢复页面滚动", "Ẩn màn hình chặn adblock và khôi phục cuộn trang", "Скрывать блокировщики с просьбой отключить AdBlock и вернуть прокрутку"],
    "stop_autoplay" => ["Stop autoplay", "Hentikan putar otomatis", "Detener reproducción automática", "禁止自动播放", "Chặn tự động phát", "Запретить автовоспроизведение"],
    "stop_autoplay_desc" => ["Video and sound wait until you click the page", "Video dan audio menunggu sampai Anda mengklik halaman", "El video y el audio esperan hasta que hagas clic", "视频和音频需点击页面后才播放", "Video và âm thanh chờ đến khi bạn bấm vào trang", "Видео и звук ждут, пока вы не кликнете по странице"],
    "win_notifications" => ["Windows notifications", "Notifikasi Windows", "Notificaciones de Windows", "Windows 通知", "Thông báo Windows", "Уведомления Windows"],
    "win_notifications_desc" => ["Messages from sites you allow, finished downloads, and updates", "Pesan dari situs yang diizinkan, unduhan selesai, dan pembaruan", "Mensajes de sitios permitidos, descargas y actualizaciones", "允许的网站消息、下载完成与版本更新提醒", "Tin nhắn từ trang cho phép, tải xong và cập nhật", "Сообщения сайтов, завершённые загрузки и обновления"],
    "pages_saved_suffix" => ["pages saved on this computer", "halaman tersimpan di komputer ini", "páginas guardadas en este equipo", "个页面保存在此电脑", "trang được lưu trên máy tính này", "страниц сохранено на этом ПК"],
    "clear_history" => ["Clear history", "Hapus riwayat", "Borrar historial", "清除历史", "Xóa lịch sử", "Очистить историю"],
    "cookies_cache_data" => ["Cookies, cache, and site data", "Cookie, cache, dan data situs", "Cookies, caché y datos de sitios", "Cookie、缓存和网站数据", "Cookie, bộ đệm và dữ liệu trang", "Cookie, кэш и данные сайтов"],
    "cookies_cache_desc" => ["You will be signed out of every site", "Anda akan keluar dari semua situs yang sedang login", "Se cerrará la sesión en todos los sitios", "所有网站的登录状态都将被退出", "Bạn sẽ bị đăng xuất khỏi mọi trang web", "Вы выйдете из аккаунтов на всех сайтах"],
    "clear_data" => ["Clear data", "Hapus data", "Borrar datos", "清除数据", "Xóa dữ liệu", "Очистить данные"],

    // Settings: DNS
    "dns_system" => ["System", "Sistem", "Sistema", "系统", "Hệ thống", "Системный"],
    "dns_system_desc" => ["Follows Windows", "Mengikuti Windows", "Sigue a Windows", "跟随 Windows", "Theo Windows", "Как в Windows"],
    "dns_quad9_desc" => ["Blocks harmful sites", "Blokir situs berbahaya", "Bloquea sitios dañinos", "拦截恶意网站", "Chặn trang độc hại", "Блокирует угрозы"],
    "dns_adguard_desc" => ["Blocks ads", "Blokir iklan", "Bloquea anuncios", "拦截广告", "Chặn quảng cáo", "Блокирует рекламу"],
    "dns_cleanbrowsing_desc" => ["Family friendly", "Ramah keluarga", "Filtro familiar", "家庭安全过滤", "An toàn gia đình", "Семейный фильтр"],
    "dns_custom" => ["Custom", "Kustom", "Personalizado", "自定义", "Tùy chỉnh", "Свой"],
    "dns_custom_desc" => ["Your own DoH server", "Server DoH milik Anda", "Tu propio servidor DoH", "自定义 DoH 服务器", "Máy chủ DoH riêng", "Свой DoH-сервер"],
    "using_chosen_dns" => ["Using your chosen DNS", "DNS yang sedang dipilih", "DNS seleccionado", "当前所选 DNS", "Đang dùng DNS đã chọn", "Используемый DNS"],
    "dns_status_off" => ["Using Windows system DNS resolver.", "Menggunakan resolver DNS bawaan Windows.", "Usando el DNS del sistema de Windows.", "正在使用 Windows 系统默认 DNS 解析器。", "Đang dùng trình phân giải DNS của Windows.", "Используется системный DNS Windows."],
    "dns_status_on" => ["Encrypted over HTTPS, and only inside KryonWeb (applies on restart).", "Terenkripsi lewat HTTPS khusus di KryonWeb (berlaku setelah restart).", "Cifrado por HTTPS solo en KryonWeb (se aplica al reiniciar).", "仅在 KryonWeb 内通过 HTTPS 加密解析（重启后生效）。", "Mã hóa qua HTTPS chỉ trong KryonWeb (áp dụng khi khởi động lại).", "Шифруется по HTTPS только в KryonWeb (после перезапуска)."],

    // Settings: Performance
    "perf_app_prefix" => ["KryonWeb app", "Aplikasi KryonWeb", "App KryonWeb", "KryonWeb 主程序", "Ứng dụng KryonWeb", "Приложение KryonWeb"],
    "perf_engine_suffix" => ["the rest is the web engine", "sisanya adalah mesin web", "el resto es el motor web", "其余为网页渲染引擎", "phần còn lại là nhân web", "остальное — веб-движок"],
    "tabs_asleep" => ["tabs asleep", "tab tertidur", "pestañas dormidas", "个休眠标签", "thẻ đang ngủ", "спящих вкладок"],
    "tabs_not_loaded" => ["tabs not loaded", "tab belum dimuat", "pestañas sin cargar", "个未加载标签", "thẻ chưa tải", "незагруженных вкладок"],
    "details_btn" => ["Details", "Rincian", "Detalles", "详情", "Chi tiết", "Подробнее"],
    "memory_limit" => ["Memory limit", "Batas memori", "Límite de memoria", "内存上限", "Giới hạn bộ nhớ", "Лимит памяти"],
    "memory_limit_desc" => ["Past the limit, other tabs go to sleep right away", "Bila melewati batas, tab lain langsung ditidurkan", "Al superar el límite, otras pestañas duermen al instante", "超过上限时，其他标签页将立即进入休眠", "Khi vượt giới hạn, các thẻ khác sẽ ngủ ngay lập tức", "При превышении остальные вкладки сразу засыпают"],
    "reduce_ssd" => ["Reduce SSD writes", "Kurangi penulisan SSD", "Reducir escrituras SSD", "减少 SSD 写入", "Giảm ghi vào SSD", "Снизить запись на SSD"],
    "reduce_ssd_desc" => ["Web cache stays in memory only. Pages may load more slowly", "Cache web hanya di RAM. Halaman mungkin sedikit lebih lambat", "La caché solo queda en RAM. Las páginas pueden cargar más lento", "网页缓存仅保留在内存中，加载可能稍慢", "Bộ đệm web chỉ lưu trong RAM. Trang có thể tải chậm hơn", "Кэш хранится только в ОЗУ. Страницы могут открываться медленнее"],
    "hw_accel" => ["Hardware acceleration", "Akselerasi perangkat keras", "Aceleración por hardware", "硬件加速", "Tăng tốc phần cứng", "Аппаратное ускорение"],
    "hw_accel_desc" => ["Turn off if videos blur or sites look broken (restart required)", "Matikan jika video buram atau tampilan situs rusak (perlu restart)", "Desactívalo si el video se ve borroso o roto (requiere reinicio)", "若视频模糊或页面显示异常可关闭（需重启）", "Tắt nếu video bị mờ hoặc trang hiển thị lỗi (cần khởi động lại)", "Отключите при размытии видео или сбоях (нужен перезапуск)"],

    // Settings: Shortcuts
    "sc_new_tab" => ["New tab", "Tab baru", "Nueva pestaña", "新建标签页", "Thẻ mới", "Новая вкладка"],
    "sc_new_window" => ["New window", "Jendela baru", "Nueva ventana", "新建窗口", "Cửa sổ mới", "Новое окно"],
    "sc_new_private" => ["New private window", "Tab privat baru", "Nueva ventana privada", "新建隐私标签页", "Cửa sổ riêng tư mới", "Новое приватное окно"],
    "sc_new_ember" => ["New Ember tab", "Tab Ember baru", "Nueva pestaña Ember", "新建 Ember 标签页", "Thẻ Ember mới", "Новая вкладка Ember"],
    "sc_close_tab" => ["Close tab", "Tutup tab", "Cerrar pestaña", "关闭标签页", "Đóng thẻ", "Закрыть вкладку"],
    "sc_reopen_tab" => ["Reopen closed tab", "Buka kembali tab tertutup", "Reabrir pestaña cerrada", "重新打开已关闭标签页", "Mở lại thẻ đã đóng", "Открыть закрытую вкладку"],
    "sc_focus_addr" => ["Focus address bar", "Fokus bilah alamat", "Enfocar barra de direcciones", "聚焦地址栏", "Chọn thanh địa chỉ", "Фокус на адресную строку"],
    "sc_toggle_vtabs" => ["Toggle vertical tabs", "Alihkan tab vertikal", "Alternar pestañas verticales", "切换竖向标签页", "Bật/tắt thẻ dọc", "Переключить вертикальные вкладки"],
    "sc_toggle_bmbar" => ["Toggle bookmarks bar", "Alihkan baris markah", "Alternar barra de marcadores", "切换书签栏", "Bật/tắt thanh dấu trang", "Переключить панель закладок"],
    "sc_bookmark_page" => ["Bookmark current page", "Tandai halaman saat ini", "Añadir página a marcadores", "将当前页加入书签", "Đánh dấu trang hiện tại", "Добавить страницу в закладки"],
    "sc_history_dl" => ["History / Downloads", "Riwayat / Unduhan", "Historial / Descargas", "历史记录 / 下载", "Lịch sử / Tải xuống", "История / Загрузки"],
    "sc_reload_page" => ["Reload page", "Muat ulang halaman", "Recargar página", "重新加载页面", "Tải lại trang", "Перезагрузить страницу"],
    "sc_open_downloads" => ["Downloads", "Unduhan", "Descargas", "下载内容", "Tải xuống", "Загрузки"],
    "sc_fullscreen" => ["Fullscreen", "Layar penuh", "Pantalla completa", "全屏", "Toàn màn hình", "Полный экран"],
    "sc_screenshot" => ["Screenshot (Visible)", "Tangkapan layar (Terlihat)", "Captura (Visible)", "截图 (可见区域)", "Chụp màn hình", "Скриншот (видимая)"],
    "sc_screenshot_full" => ["Screenshot (Full page)", "Tangkapan layar (Penuh)", "Captura (Completa)", "截图 (整页)", "Chụp toàn trang", "Скриншот (вся страница)"],
    "sc_screenshot_region" => ["Screenshot (Area)", "Tangkapan layar (Area)", "Captura (Área)", "截图 (区域)", "Chụp vùng chọn", "Скриншот (область)"],
    "sc_scan_qr" => ["Scan QR Code", "Pindai Kode QR", "Escanear QR", "扫描二维码", "Quét mã QR", "Сканировать QR"],
    "sc_press_keys" => ["Press keys...", "Tekan tombol...", "Pulsa teclas...", "请按下快捷键...", "Nhấn tổ hợp phím...", "Нажмите клавиши..."],
    "sc_reset_defaults" => ["Reset Defaults", "Reset Bawaan", "Restablecer", "恢复默认", "Đặt lại mặc định", "Сбросить"],
    "sc_click_rebind_hint" => ["Click any shortcut pill to rebind it (Esc to cancel).", "Klik tombol pintasan mana saja untuk mengubah (Esc untuk batal).", "Haz clic en un atajo para reasignarlo (Esc para cancelar).", "点击任意快捷键胶囊即可重新绑定（按 Esc 取消）。", "Nhấp vào phím tắt để đổi lại (Esc để hủy).", "Нажмите на сочетание клавиш для переназначения (Esc — отмена)."],

    // Settings: Account & Data
    "syncing_drive" => ["Syncing with Google Drive...", "Menyinkronkan dengan Google Drive...", "Sincronizando con Google Drive...", "正在与 Google Drive 同步...", "Đang đồng bộ với Google Drive...", "Синхронизация с Google Диском..."],
    "signed_in_google" => ["Signed in with Google", "Masuk dengan Google", "Sesión iniciada con Google", "已登录 Google 账号", "Đã đăng nhập bằng Google", "Выполнен вход через Google"],
    "syncing_btn" => ["Syncing...", "Menyinkron...", "Sincronizando...", "同步中...", "Đang đồng bộ...", "Синхронизация..."],
    "sync_now" => ["Sync now", "Sinkron sekarang", "Sincronizar", "立即同步", "Đồng bộ ngay", "Синхронизировать"],
    "sign_out" => ["Sign out", "Keluar", "Cerrar sesión", "退出登录", "Đăng xuất", "Выйти"],
    "waiting_google" => ["Waiting for Google sign-in...", "Menunggu login Google...", "Esperando inicio de sesión...", "正在等待 Google 登录...", "Đang chờ đăng nhập Google...", "Ожидание входа в Google..."],
    "not_signed_in" => ["Not signed in", "Belum masuk", "Sin iniciar sesión", "未登录", "Chưa đăng nhập", "Вход не выполнен"],
    "name_photo_hint" => ["Your name and photo appear in KryonWeb", "Nama dan foto profil Anda akan tampil di KryonWeb", "Tu nombre y foto aparecerán en KryonWeb", "你的姓名和头像将显示在 KryonWeb 中", "Tên và ảnh của bạn sẽ hiển thị trong KryonWeb", "Ваше имя и фото отображаются в KryonWeb"],
    "opening_btn" => ["Opening...", "Membuka...", "Abriendo...", "正在打开...", "Đang mở...", "Открытие..."],
    "sign_in_google" => ["Sign in with Google", "Masuk dengan Google", "Iniciar con Google", "使用 Google 登录", "Đăng nhập Google", "Войти через Google"],
    "account_privacy" => ["Account privacy", "Privasi akun", "Privacidad de la cuenta", "账号隐私", "Quyền riêng tư tài khoản", "Приватность аккаунта"],
    "account_privacy_desc" => ["Only your name, email, and photo are kept, on this computer only", "Hanya nama, email, dan foto Anda yang disimpan secara lokal di komputer ini", "Solo se guardan tu nombre, correo y foto en este equipo", "仅在本地电脑保存你的姓名、邮箱和头像", "Chỉ lưu tên, email và ảnh ngay trên máy tính này", "Имя, email и фото хранятся только на этом компьютере"],
    "sync_devices_opt" => ["Sync across devices (optional)", "Sinkronisasi antar perangkat (opsional)", "Sincronizar entre dispositivos (opcional)", "跨设备同步（可选）", "Đồng bộ giữa các thiết bị (tùy chọn)", "Синхронизация между устройствами"],
    "sync_devices_desc" => ["Copies bookmarks, history, and settings to your own Google Drive", "Menyalin markah, riwayat, dan pengaturan ke Google Drive pribadi Anda", "Copia marcadores, historial y ajustes a tu Google Drive", "将书签、历史记录与设置同步到你自己的 Google Drive", "Sao lưu dấu trang, lịch sử và cài đặt lên Google Drive của bạn", "Копирует закладки, историю и настройки в ваш Google Диск"],
    "data_heading" => ["Data", "Data", "Datos", "数据", "Dữ liệu", "Данные"],
    "import_bm_hist" => ["Import bookmarks and history", "Impor markah dan riwayat", "Importar marcadores e historial", "导入书签与历史记录", "Nhập dấu trang và lịch sử", "Импорт закладок и истории"],
    "import_bm_hist_desc" => ["From another browser on this computer, or from an HTML file", "Dari browser lain di komputer ini, atau dari file HTML", "Desde otro navegador en este equipo o un archivo HTML", "从本机其他浏览器或 HTML 文件导入", "Từ trình duyệt khác trên máy này hoặc tệp HTML", "Из другого браузера на этом ПК или HTML-файла"],
    "import_btn" => ["Import", "Impor", "Importar", "导入", "Nhập", "Импорт"],
    "import_passwords" => ["Import passwords", "Impor kata sandi", "Importar contraseñas", "导入密码", "Nhập mật khẩu", "Импорт паролей"],
    "import_passwords_desc" => ["A CSV file exported from another browser or password manager", "File CSV hasil ekspor dari browser lain atau pengelola sandi", "Archivo CSV exportado de otro navegador o gestor", "来自其他浏览器或密码管理器导出的 CSV 文件", "Tệp CSV xuất từ trình duyệt hoặc trình quản lý mật khẩu khác", "CSV-файл из другого браузера или менеджера паролей"],
    "export_bookmarks" => ["Export bookmarks", "Ekspor markah", "Exportar marcadores", "导出书签", "Xuất dấu trang", "Экспорт закладок"],
    "export_bookmarks_desc" => ["An HTML file that other browsers can open", "File HTML yang dapat dibuka oleh browser lain", "Un archivo HTML compatible con otros navegadores", "可供其他浏览器打开的 HTML 文件", "Tệp HTML mà trình duyệt khác có thể mở", "HTML-файл, который откроют другие браузеры"],
    "export_btn" => ["Export", "Ekspor", "Exportar", "导出", "Xuất", "Экспорт"],
    "data_folder_lbl" => ["Data folder", "Folder data", "Carpeta de datos", "数据文件夹", "Thư mục dữ liệu", "Папка данных"],
    "full_backup_lbl" => ["Full browser backup", "Cadangan browser lengkap", "Copia de seguridad completa", "完整浏览器备份", "Sao lưu trình duyệt đầy đủ", "Полная резервная копия"],
    "full_backup_desc" => ["Export or restore settings, bookmarks, history, notes, and filters in one file", "Ekspor atau pulihkan pengaturan, markah, riwayat, catatan, dan filter dalam satu file", "Exporta o restaura ajustes, marcadores, historial, notas y filtros en un archivo", "将设置、书签、历史、笔记和规则打包为单个文件导出或恢复", "Xuất hoặc khôi phục cài đặt, dấu trang, lịch sử, ghi chú và bộ lọc trong một tệp", "Экспорт и восстановление настроек, закладок, истории, заметок и фильтров"],
    "backup_btn" => ["Backup", "Cadangkan", "Respaldar", "备份", "Sao lưu", "Сохранить"],
    "restore_btn" => ["Restore", "Pulihkan", "Restaurar", "恢复", "Khôi phục", "Восстановить"],
    "open_folder" => ["Open folder", "Buka folder", "Abrir carpeta", "打开文件夹", "Mở thư mục", "Открыть папку"],

    // Settings: About
    "version_word" => ["Version", "Versi", "Versión", "版本", "Phiên bản", "Версия"],
    "about_engine_prefix" => ["App written in Rust  ·  Web engine: WebView2", "Dibuat dengan Rust  ·  Mesin web: WebView2", "Escrito en Rust  ·  Motor web: WebView2", "基于 Rust 构建  ·  网页引擎：WebView2", "Viết bằng Rust  ·  Nhân web: WebView2", "Написано на Rust  ·  Движок: WebView2"],
    "auto_check_upd" => ["Tell me about new versions", "Beri tahu jika ada versi baru", "Avisar de nuevas versiones", "自动检查新版本", "Thông báo khi có phiên bản mới", "Сообщать о новых версиях"],
    "auto_check_upd_desc" => ["KryonWeb asks GitHub for the latest release", "KryonWeb memeriksa rilis terbaru di GitHub secara otomatis", "KryonWeb consulta GitHub para ver la última versión", "KryonWeb 自动向 GitHub 查询最新版本", "KryonWeb kiểm tra bản phát hành mới nhất trên GitHub", "KryonWeb проверяет свежие релизы на GitHub"],
    "replay_tour" => ["Replay the welcome tour", "Putar ulang tur sambutan", "Repetir el recorrido inicial", "重播欢迎引导", "Xem lại hướng dẫn chào mừng", "Повторить приветственный тур"],
    "replay_tour_desc" => ["Opening animation and first choices", "Animasi pembuka dan pilihan awal", "Animación de apertura y ajustes iniciales", "开场动画与初始设置", "Hoạt ảnh mở đầu và các lựa chọn ban đầu", "Вступительная анимация и первые настройки"],
    "play_btn" => ["Play", "Putar", "Iniciar", "播放", "Phát", "Запустить"],
    "app_update" => ["Application Update", "Pembaruan Aplikasi", "Actualización de la aplicación", "应用更新", "Cập nhật ứng dụng", "Обновление приложения"],
    "updating_btn" => ["Updating...", "Memperbarui...", "Actualizando...", "更新中...", "Đang cập nhật...", "Обновление..."],
    "download_update" => ["Download & Update", "Unduh & Perbarui", "Descargar y actualizar", "下载并更新", "Tải & Cập nhật", "Скачать и обновить"],
    "checking_btn" => ["Checking...", "Memeriksa...", "Comprobando...", "检查中...", "Đang kiểm tra...", "Проверка..."],
    "check_updates" => ["Check updates", "Cek pembaruan", "Buscar cambios", "检查更新", "Kiểm tra", "Проверить"],
    "mode_portable" => ["Portable", "Portabel", "Portátil", "便携版", "Di động", "Портативная"],
    "mode_installed" => ["Installed", "Terinstal", "Instalado", "安装版", "Đã cài đặt", "Установлена"],
    "meta_developer" => ["Developer", "Pengembang", "Desarrollador", "开发者", "Nhà phát triển", "Разработчик"],
    "meta_org" => ["Organization", "Organisasi", "Organización", "组织", "Tổ chức", "Организация"],
    "meta_donate" => ["Donate", "Donasi", "Donar", "赞助支持", "Ủng hộ", "Поддержать"],
    "meta_license" => ["License", "Lisensi", "Licencia", "许可证", "Giấy phép", "Лицензия"],
    "meta_app_folder" => ["App Folder", "Folder Aplikasi", "Carpeta de app", "程序目录", "Thư mục ứng dụng", "Папка программы"],
    "meta_data_folder" => ["Data Folder", "Folder Data", "Carpeta de datos", "数据目录", "Thư mục dữ liệu", "Папка данных"],
    "donate_sociabuzz" => ["Donate via SociaBuzz", "Donasi via SociaBuzz", "Donar en SociaBuzz", "通过 SociaBuzz 赞助", "Ủng hộ qua SociaBuzz", "Поддержать (SociaBuzz)"],
    "github_profile" => ["GitHub Profile", "Profil GitHub", "Perfil de GitHub", "GitHub 主页", "Hồ sơ GitHub", "Профиль GitHub"],

    // Start Page, Chrome & Tooltips (ui.rs)
    "ember_private_session" => ["Ember private session", "Sesi privat Ember", "Sesión privada Ember", "Ember 隐私会话", "Phiên riêng tư Ember", "Приватный сеанс Ember"],
    "greet_morning" => ["Good morning", "Selamat pagi", "Buenos días", "早上好", "Chào buổi sáng", "Доброе утро"],
    "greet_afternoon" => ["Good afternoon", "Selamat siang", "Buenas tardes", "下午好", "Chào buổi chiều", "Добрый день"],
    "greet_evening" => ["Good evening", "Selamat malam", "Buenas noches", "晚上好", "Chào buổi tối", "Добрый вечер"],
    "dow_0" => ["Sunday", "Minggu", "Domingo", "星期日", "Chủ Nhật", "Воскресенье"],
    "dow_1" => ["Monday", "Senin", "Lunes", "星期一", "Thứ Hai", "Понедельник"],
    "dow_2" => ["Tuesday", "Selasa", "Martes", "星期二", "Thứ Ba", "Вторник"],
    "dow_3" => ["Wednesday", "Rabu", "Miércoles", "星期三", "Thứ Tư", "Среда"],
    "dow_4" => ["Thursday", "Kamis", "Jueves", "星期四", "Thứ Năm", "Четверг"],
    "dow_5" => ["Friday", "Jumat", "Viernes", "星期五", "Thứ Sáu", "Пятница"],
    "dow_6" => ["Saturday", "Sabtu", "Sábado", "星期六", "Thứ Bảy", "Суббота"],
    "mon_1" => ["January", "Januari", "Enero", "1月", "Tháng 1", "января"],
    "mon_2" => ["February", "Februari", "Febrero", "2月", "Tháng 2", "февраля"],
    "mon_3" => ["March", "Maret", "Marzo", "3月", "Tháng 3", "марта"],
    "mon_4" => ["April", "April", "Abril", "4月", "Tháng 4", "апреля"],
    "mon_5" => ["May", "Mei", "Mayo", "5月", "Tháng 5", "мая"],
    "mon_6" => ["June", "Juni", "Junio", "6月", "Tháng 6", "июня"],
    "mon_7" => ["July", "Juli", "Julio", "7月", "Tháng 7", "июля"],
    "mon_8" => ["August", "Agustus", "Agosto", "8月", "Tháng 8", "августа"],
    "mon_9" => ["September", "September", "Septiembre", "9月", "Tháng 9", "сентября"],
    "mon_10" => ["October", "Oktober", "Octubre", "10月", "Tháng 10", "октября"],
    "mon_11" => ["November", "November", "Noviembre", "11月", "Tháng 11", "ноября"],
    "mon_12" => ["December", "Desember", "Diciembre", "12月", "Tháng 12", "декабря"],
    "start_search_placeholder" => ["Search the web or type an address", "Cari di web atau ketik alamat situs", "Busca en la web o escribe una dirección", "搜索网页或输入网址", "Tìm trên web hoặc nhập địa chỉ", "Поиск в сети или ввод адреса"],
    "vtab_new_tab" => ["+ New Tab", "+ Tab Baru", "+ Nueva pestaña", "+ 新标签页", "+ Thẻ mới", "+ Вкладка"],
    "tt_expand_vtabs" => ["Expand vertical tabs", "Perluas tab vertikal", "Expandir pestañas verticales", "展开竖向标签页", "Mở rộng thẻ dọc", "Развернуть вертикальные вкладки"],
    "tt_collapse_vtabs" => ["Collapse vertical tabs", "Lipat tab vertikal", "Contraer pestañas verticales", "收起竖向标签页", "Thu gọn thẻ dọc", "Свернуть вертикальные вкладки"],
    "tt_collapse_icons" => ["Collapse to circular icons", "Lipat menjadi ikon bulat", "Contraer a iconos", "收起为圆形图标", "Thu gọn thành biểu tượng", "Свернуть в значки"],
    "tt_toggle_panel" => ["Toggle side panel", "Alihkan panel samping", "Alternar panel lateral", "切换侧边栏", "Bật/tắt bảng bên", "Боковая панель"],
    "tt_back" => ["Back (Alt+Left)", "Kembali (Alt+Left)", "Atrás (Alt+Izq)", "后退 (Alt+Left)", "Quay lại (Alt+Left)", "Назад (Alt+Влево)"],
    "tt_forward" => ["Forward (Alt+Right)", "Maju (Alt+Right)", "Adelante (Alt+Der)", "前进 (Alt+Right)", "Tiến tới (Alt+Right)", "Вперёд (Alt+Вправо)"],
    "tt_adblock" => ["Ad & tracker shield", "Perisai iklan & pelacak", "Escudo de anuncios", "广告与追踪拦截", "Lá chắn quảng cáo", "Блокировка рекламы и трекеров"],
    "tt_add_taskbar" => ["Add tab to taskbar", "Tambahkan tab ke taskbar", "Añadir pestaña a la barra", "将标签页固定到任务栏", "Thêm thẻ vào thanh tác vụ", "Добавить вкладку на панель задач"],
    "tt_zoom_reset" => ["Reset zoom (100%)", "Reset zoom (100%)", "Restablecer zoom (100%)", "重置缩放 (100%)", "Đặt lại thu phóng (100%)", "Сбросить масштаб (100%)"],
    "tt_open_in_kryon" => ["Open in KryonWeb", "Buka di KryonWeb", "Abrir en KryonWeb", "在 KryonWeb 中打开", "Mở trong KryonWeb", "Открыть в KryonWeb"],
    "tt_quick_translate" => ["Quick translate", "Terjemah cepat", "Traducción rápida", "快速翻译", "Dịch nhanh", "Быстрый перевод"],
    "tt_bookmark_page" => ["Bookmark this page (Ctrl+D)", "Tandai halaman ini (Ctrl+D)", "Añadir a marcadores (Ctrl+D)", "收藏此页 (Ctrl+D)", "Đánh dấu trang này (Ctrl+D)", "В закладки (Ctrl+D)"],
    "tt_reload" => ["Reload (F5)", "Muat ulang (F5)", "Recargar (F5)", "刷新 (F5)", "Tải lại (F5)", "Обновить (F5)"],
    "tt_profile" => ["Sign in / Profile", "Masuk / Profil", "Iniciar sesión / Perfil", "登录 / 个人资料", "Đăng nhập / Hồ sơ", "Вход / Профиль"],
    "tt_mini_player" => ["Mini player", "Pemutar mini", "Minireproductor", "迷你播放器", "Trình phát mini", "Мини-плеер"],
    "tt_history" => ["History (Ctrl+H)", "Riwayat (Ctrl+H)", "Historial (Ctrl+H)", "历史记录 (Ctrl+H)", "Lịch sử (Ctrl+H)", "История (Ctrl+H)"],
    "tt_downloads" => ["Downloads (Ctrl+J)", "Unduhan (Ctrl+J)", "Descargas (Ctrl+J)", "下载 (Ctrl+J)", "Tải xuống (Ctrl+J)", "Загрузки (Ctrl+J)"],
    "tt_menu" => ["Menu", "Menu", "Menú", "菜单", "Trình đơn", "Меню"],
    "tt_minimize" => ["Minimize", "Perkecil", "Minimizar", "最小化", "Thu nhỏ", "Свернуть"],
    "tt_maximize" => ["Maximize / Restore", "Perbesar / Pulihkan", "Maximizar / Restaurar", "最大化 / 还原", "Phóng to / Khôi phục", "Развернуть / Восстановить"],
    "tt_close" => ["Close", "Tutup", "Cerrar", "关闭", "Đóng", "Закрыть"],
    "tt_new_tab" => ["New tab (Ctrl+T)", "Tab baru (Ctrl+T)", "Nueva pestaña (Ctrl+T)", "新建标签页 (Ctrl+T)", "Thẻ mới (Ctrl+T)", "Новая вкладка (Ctrl+T)"],
    "tt_ember_tab" => ["Ember tab (Ctrl+Shift+E)", "Tab Ember (Ctrl+Shift+E)", "Pestaña Ember (Ctrl+Shift+E)", "Ember 标签 (Ctrl+Shift+E)", "Thẻ Ember (Ctrl+Shift+E)", "Вкладка Ember (Ctrl+Shift+E)"],
    "tt_more_bookmarks" => ["More bookmarks", "Markah lainnya", "Más marcadores", "更多书签", "Thêm dấu trang", "Другие закладки"],

    // Popups & Context Menus (popup.rs)
    "choose_own_image" => ["Choose your own image", "Pilih gambar sendiri", "Elegir tu propia imagen", "选择本地图片", "Chọn ảnh của riêng bạn", "Выбрать своё изображение"],
    "appearance_settings" => ["Appearance settings", "Pengaturan tampilan", "Ajustes de apariencia", "外观设置", "Cài đặt giao diện", "Настройки внешнего вида"],
    "shown_start_page" => ["Shown on the start page", "Ditampilkan di halaman awal", "Mostrar en página de inicio", "在起始页显示", "Hiển thị trên trang bắt đầu", "Показывать на стартовой"],
    "clock_lbl" => ["Clock", "Jam", "Reloj", "时钟", "Đồng hồ", "Часы"],
    "clock_12h_lbl" => ["12-hour format", "Format 12 jam", "Formato de 12 horas", "12 小时制", "Định dạng 12 giờ", "12-часовой формат"],
    "greeting_date_lbl" => ["Greeting and date", "Sapaan dan tanggal", "Saludo y fecha", "问候语与日期", "Lời chào và ngày tháng", "Приветствие и дата"],
    "bottom_buttons_lbl" => ["Bottom buttons", "Tombol bawah", "Botones inferiores", "底部按钮", "Nút phía dưới", "Нижние кнопки"],
    "restore_defaults" => ["Restore defaults", "Kembalikan bawaan", "Restaurar valores", "恢复默认", "Khôi phục mặc định", "Сбросить настройки"],
    "private_window" => ["Private window", "Jendela privat", "Ventana privada", "隐私窗口", "Cửa sổ riêng tư", "Приватное окно"],
    "zoom_lbl" => ["Zoom", "Perbesaran", "Zoom", "缩放", "Thu phóng", "Масштаб"],
    "reader_mode" => ["Reader mode", "Mode baca", "Modo lectura", "阅读模式", "Chế độ đọc", "Режим чтения"],
    "save_lbl" => ["Save", "Simpan", "Guardar", "保存", "Lưu", "Сохранить"],
    "print_lbl" => ["Print", "Cetak", "Imprimir", "打印", "In", "Печать"],
    "load_from_crx" => ["Load from .crx file", "Muat dari file .crx", "Cargar archivo .crx", "从 .crx 文件加载", "Tải từ tệp .crx", "Загрузить из .crx"],
    "load_from_folder" => ["Load from folder", "Muat dari folder", "Cargar desde carpeta", "从文件夹加载", "Tải từ thư mục", "Загрузить из папки"],
    "manage_extensions" => ["Manage extensions", "Kelola ekstensi", "Gestionar extensiones", "管理扩展", "Quản lý tiện ích", "Управление расширениями"],
    "no_browsers_detected" => ["No other browsers detected", "Tidak ada browser lain terdeteksi", "No se detectaron navegadores", "未检测到其他浏览器", "Không phát hiện trình duyệt khác", "Другие браузеры не найдены"],
    "from_html_file" => ["From an HTML file...", "Dari file HTML...", "Desde archivo HTML...", "从 HTML 文件导入...", "Từ tệp HTML...", "Из HTML-файла..."],
    "empty_folder" => ["Empty folder", "Folder kosong", "Carpeta vacía", "空文件夹", "Thư mục trống", "Пустая папка"],
    "view_all_bookmarks" => ["View all in Bookmarks panel...", "Lihat semua di panel Markah...", "Ver todos en Marcadores...", "在书签面板中查看全部...", "Xem tất cả trong bảng Dấu trang...", "Открыть все в панели закладок..."],
    "bm_open_all" => ["Open All Bookmarks", "Buka Semua Markah", "Abrir todos los marcadores", "打开全部书签", "Mở tất cả dấu trang", "Открыть все закладки"],
    "bm_edit_folder" => ["Edit Folder...", "Ubah Folder...", "Editar carpeta...", "编辑文件夹...", "Sửa thư mục...", "Изменить папку..."],
    "bm_delete_folder" => ["Delete Folder", "Hapus Folder", "Eliminar carpeta", "删除文件夹", "Xóa thư mục", "Удалить папку"],
    "bm_sort_name" => ["Sort By Name", "Urutkan Nama", "Ordenar por nombre", "按名称排序", "Sắp xếp theo tên", "Сортировать по имени"],
    "bm_cut" => ["Cut", "Potong", "Cortar", "剪切", "Cắt", "Вырезать"],
    "bm_paste" => ["Paste", "Tempel", "Pegar", "粘贴", "Dán", "Вставить"],
    "bm_add_bookmark" => ["Add Bookmark...", "Tambah Markah...", "Añadir marcador...", "添加书签...", "Thêm dấu trang...", "Добавить закладку..."],
    "bm_add_folder" => ["Add Folder...", "Tambah Folder...", "Añadir carpeta...", "新建文件夹...", "Thêm thư mục...", "Создать папку..."],
    "bm_open_new_tab" => ["Open in New Tab", "Buka di Tab Baru", "Abrir en nueva pestaña", "在新标签页打开", "Mở trong thẻ mới", "Открыть в новой вкладке"],
    "bm_open_private" => ["Open in Private Tab", "Buka di Tab Privat", "Abrir en pestaña privada", "在隐私标签页打开", "Mở trong thẻ riêng tư", "Открыть в приватной вкладке"],
    "bm_edit_bookmark" => ["Edit Bookmark...", "Ubah Markah...", "Editar marcador...", "编辑书签...", "Sửa dấu trang...", "Изменить закладку..."],
    "bm_delete_bookmark" => ["Delete Bookmark", "Hapus Markah", "Eliminar marcador", "删除书签", "Xóa dấu trang", "Удалить закладку"],
    "bm_toolbar" => ["Bookmarks Toolbar", "Bilah Markah", "Barra de marcadores", "书签工具栏", "Thanh dấu trang", "Панель закладок"],
    "bm_show_other" => ["Show Other Bookmarks", "Tampilkan Markah Lainnya", "Mostrar otros marcadores", "显示其他书签", "Hiện dấu trang khác", "Показывать другие закладки"],
    "bm_manage" => ["Manage Bookmarks", "Kelola Markah", "Gestionar marcadores", "管理书签", "Quản lý dấu trang", "Диспетчер закладок"],
    "bm_always_show" => ["Always Show", "Selalu Tampilkan", "Mostrar siempre", "始终显示", "Luôn hiển thị", "Показывать всегда"],
    "bm_only_newtab" => ["Only Show on New Tab", "Hanya di Tab Baru", "Solo en nueva pestaña", "仅在新标签页显示", "Chỉ hiện ở thẻ mới", "Только на новой вкладке"],
    "bm_never_show" => ["Never Show", "Jangan Tampilkan", "No mostrar nunca", "从不显示", "Không bao giờ hiện", "Не показывать"],
    "sign_in_sync_hint" => ["Sign in to sync across devices", "Masuk untuk sinkronisasi antar perangkat", "Inicia sesión para sincronizar", "登录以跨设备同步", "Đăng nhập để đồng bộ thiết bị", "Войдите для синхронизации"],
    "sync_across_devices" => ["Sync across devices", "Sinkronisasi antar perangkat", "Sincronizar dispositivos", "跨设备同步", "Đồng bộ giữa các thiết bị", "Синхронизация устройств"],
    "tab_duplicate" => ["Duplicate Tab", "Duplikat Tab", "Duplicar pestaña", "复制标签页", "Nhân đôi thẻ", "Дублировать вкладку"],
    "tab_pin" => ["Pin Tab", "Sematkan Tab", "Fijar pestaña", "固定标签页", "Ghim thẻ", "Закрепить вкладку"],
    "tab_unpin" => ["Unpin Tab", "Lepas Sematan Tab", "Desfijar pestaña", "取消固定标签页", "Bỏ ghim thẻ", "Открепить вкладку"],
    "tab_mute" => ["Mute Tab", "Bisukan Tab", "Silenciar pestaña", "静音标签页", "Tắt tiếng thẻ", "Отключить звук"],
    "tab_unmute" => ["Unmute Tab", "Aktifkan Suara Tab", "Activar sonido", "取消静音", "Bật tiếng thẻ", "Включить звук"],
    "tab_add_group" => ["Add to Group", "Masukkan ke Grup", "Añadir a grupo", "添加到分组", "Thêm vào nhóm", "Добавить в группу"],
    "tab_close_others" => ["Close Other Tabs", "Tutup Tab Lainnya", "Cerrar otras pestañas", "关闭其他标签页", "Đóng các thẻ khác", "Закрыть другие вкладки"],
    "grp_work" => ["Work", "Kerja", "Trabajo", "工作", "Công việc", "Работа"],
    "grp_dev" => ["Dev", "Dev", "Desarrollo", "开发", "Lập trình", "Разработка"],
    "grp_research" => ["Research", "Riset", "Investigación", "研究", "Nghiên cứu", "Исследования"],
    "tab_new_group" => ["New Group...", "Grup Baru...", "Nuevo grupo...", "新建分组...", "Nhóm mới...", "Новая группа..."],
    "tab_remove_group" => ["Remove from Group", "Keluarkan dari Grup", "Quitar del grupo", "移出分组", "Xóa khỏi nhóm", "Убрать из группы"],
    "grp_new_tab" => ["New tab in group", "Tab baru di grup", "Nueva pestaña en grupo", "在组中新建标签页", "Thẻ mới trong nhóm", "Новая вкладка в группе"],
    "grp_rename" => ["Rename group...", "Ubah nama grup...", "Renombrar grupo...", "重命名分组...", "Đổi tên nhóm...", "Переименовать группу..."],
    "grp_ungroup" => ["Ungroup", "Pisahkan grup", "Desagrupar", "取消分组", "Bỏ nhóm", "Разгруппировать"],
    "grp_close" => ["Close group", "Tutup grup", "Cerrar grupo", "关闭分组", "Đóng nhóm", "Закрыть группу"],
    "mem_used_word" => ["used", "terpakai", "usados", "已用", "đã dùng", "занято"],
    "mem_limit_word" => ["limit", "batas", "límite", "上限", "giới hạn", "лимит"],
    "douse_other_tabs" => ["Douse other tabs", "Tidurkan tab lain", "Dormir otras pestañas", "休眠其他标签页", "Cho các thẻ khác ngủ", "Усыпить другие вкладки"],
    "memory_details" => ["Memory details", "Rincian memori", "Detalles de memoria", "内存详情", "Chi tiết bộ nhớ", "Сведения о памяти"],
    "set_memory_limit" => ["Set the memory limit", "Atur batas memori", "Definir límite de memoria", "设置内存上限", "Đặt giới hạn bộ nhớ", "Задать лимит памяти"],
    "switch_to_tab" => ["Switch to Tab", "Pindah ke Tab", "Ir a pestaña", "切换到标签", "Chuyển thẻ", "Перейти"],
    "sleeping_word" => ["Sleeping", "Tertidur", "Dormida", "已休眠", "Đang ngủ", "Спит"],

    // Prompts & Modals (dialog.rs / app.rs)
    "prompt_edit_folder" => ["Edit Folder", "Ubah Folder", "Editar carpeta", "编辑文件夹", "Sửa thư mục", "Изменить папку"],
    "prompt_folder_name" => ["Folder name:", "Nama folder:", "Nombre de carpeta:", "文件夹名称：", "Tên thư mục:", "Имя папки:"],
    "prompt_edit_bookmark" => ["Edit Bookmark", "Ubah Markah", "Editar marcador", "编辑书签", "Sửa dấu trang", "Изменить закладку"],
    "prompt_title" => ["Title:", "Judul:", "Título:", "标题：", "Tiêu đề:", "Название:"],
    "prompt_add_bookmark" => ["Add Bookmark", "Tambah Markah", "Añadir marcador", "添加书签", "Thêm dấu trang", "Добавить закладку"],
    "prompt_add_folder" => ["Add Folder", "Tambah Folder", "Añadir carpeta", "新建文件夹", "Thêm thư mục", "Создать папку"],
    "prompt_new_tab_group" => ["New Tab Group", "Grup Tab Baru", "Nuevo grupo de pestañas", "新建标签分组", "Nhóm thẻ mới", "Новая группа вкладок"],
    "prompt_group_name" => ["Group name:", "Nama grup:", "Nombre del grupo:", "分组名称：", "Tên nhóm:", "Имя группы:"],
    "prompt_search_settings_lbl" => ["Jump to section (e.g. appearance, dns, privacy, tabs):", "Loncat ke bagian (mis. appearance, dns, privacy, tabs):", "Ir a sección (ej. appearance, dns, privacy, tabs):", "跳转到分类（如 appearance、dns、privacy、tabs）：", "Đi tới mục (vd. appearance, dns, privacy, tabs):", "Перейти к разделу (напр. appearance, dns, privacy, tabs):"],
    "prompt_add_search_engine" => ["Add Search Engine", "Tambah Mesin Pencari", "Añadir buscador", "添加搜索引擎", "Thêm công cụ tìm kiếm", "Добавить поисковик"],
    "prompt_search_name_lbl" => ["Display name (e.g. Kagi, SearXNG):", "Nama tampilan (mis. Kagi, SearXNG):", "Nombre visible (ej. Kagi, SearXNG):", "显示名称（如 Kagi、SearXNG）：", "Tên hiển thị (vd. Kagi, SearXNG):", "Название (напр. Kagi, SearXNG):"],
    "prompt_search_url_lbl" => ["Search URL with {} placeholder (e.g. https://kagi.com/search?q={}):", "URL pencarian dengan {} (mis. https://kagi.com/search?q={}):", "URL con marcador {} (ej. https://kagi.com/search?q={}):", "带 {} 占位符的搜索 URL（如 https://kagi.com/search?q={}）：", "URL tìm kiếm có {} (vd. https://kagi.com/search?q={}):", "URL поиска с {} (напр. https://kagi.com/search?q={}):"],
    "prompt_never_sleep_title" => ["Never Sleep Site", "Situs Jangan Tidur", "Sitio siempre activo", "永不休眠网站", "Trang không bao giờ ngủ", "Не усыплять сайт"],
    "prompt_never_sleep_lbl" => ["Domain or URL to keep active (e.g. spotify.com):", "Domain atau URL agar tetap aktif (mis. spotify.com):", "Dominio o URL siempre activo (ej. spotify.com):", "保持活跃的域名或网址（如 spotify.com）：", "Tên miền hoặc URL luôn chạy (vd. spotify.com):", "Домен или URL (напр. spotify.com):"],
    "prompt_download_folder_lbl" => ["Folder path for downloads:", "Lokasi folder unduhan:", "Ruta de carpeta de descargas:", "下载保存路径：", "Đường dẫn thư mục tải xuống:", "Путь к папке загрузок:"],
    "prompt_custom_doh_title" => ["Custom DoH Server", "Server DoH Kustom", "Servidor DoH personalizado", "自定义 DoH 服务器", "Máy chủ DoH tùy chỉnh", "Свой DoH-сервер"],
    "prompt_custom_doh_lbl" => ["HTTPS DNS-over-HTTPS template URL:", "URL template HTTPS DNS-over-HTTPS:", "URL de plantilla HTTPS DNS-over-HTTPS:", "HTTPS DNS-over-HTTPS 模板 URL：", "URL mẫu HTTPS DNS-over-HTTPS:", "Шаблон URL DNS-over-HTTPS:"],
    "prompt_add_password" => ["Add Password", "Tambah Kata Sandi", "Añadir contraseña", "添加密码", "Thêm mật khẩu", "Добавить пароль"],
    "prompt_website_url" => ["Website URL:", "URL Situs:", "URL del sitio:", "网站地址：", "URL trang web:", "URL сайта:"],
    "prompt_username" => ["Username / Email:", "Nama Pengguna / Email:", "Usuario / Correo:", "用户名 / 邮箱：", "Tên người dùng / Email:", "Логин / Email:"],
    "prompt_password" => ["Password:", "Kata Sandi:", "Contraseña:", "密码：", "Mật khẩu:", "Пароль:"],
    "prompt_quick_note" => ["Quick Note", "Catatan Cepat", "Nota rápida", "快速笔记", "Ghi chú nhanh", "Быстрая заметка"],
    "prompt_enter_note" => ["Enter note:", "Tulis catatan:", "Escribe una nota:", "输入笔记内容：", "Nhập ghi chú:", "Введите заметку:"],
    "prompt_install_ext_title" => ["Install Chrome Extension", "Pasang Ekstensi Chrome", "Instalar extensión de Chrome", "安装 Chrome 扩展", "Cài tiện ích Chrome", "Установить расширение Chrome"],
    "prompt_install_ext_lbl" => ["Paste Chrome Web Store URL or 32-char ID:", "Tempel URL Chrome Web Store atau ID 32 karakter:", "Pega la URL de Chrome Web Store o el ID de 32 caracteres:", "粘贴 Chrome 应用商店链接或 32 位 ID：", "Dán URL Chrome Web Store hoặc ID 32 ký tự:", "Вставьте URL Chrome Web Store или 32-символьный ID:"],
    "prompt_add_taskbar_title" => ["Add Tab to Taskbar", "Tambahkan Tab ke Taskbar", "Añadir pestaña a la barra", "将标签页添加到任务栏", "Thêm thẻ vào thanh tác vụ", "Добавить вкладку на панель задач"],
    "prompt_app_name" => ["App name:", "Nama aplikasi:", "Nombre de la app:", "应用名称：", "Tên ứng dụng:", "Имя приложения:"],
    "search_for_prefix" => ["Search for", "Cari", "Buscar", "搜索", "Tìm kiếm", "Найти"],

    // Common Toasts & Statuses (app.rs)
    "toast_bm_updated" => ["Bookmark updated.", "Markah diperbarui.", "Marcador actualizado.", "书签已更新。", "Đã cập nhật dấu trang.", "Закладка обновлена."],
    "toast_bm_deleted" => ["Bookmark deleted.", "Markah dihapus.", "Marcador eliminado.", "书签已删除。", "Đã xóa dấu trang.", "Закладка удалена."],
    "toast_bm_sorted" => ["Bookmarks sorted by name.", "Markah diurutkan berdasarkan nama.", "Marcadores ordenados por nombre.", "书签已按名称排序。", "Đã sắp xếp dấu trang theo tên.", "Закладки отсортированы по имени."],
    "toast_bm_cut" => ["Bookmark cut.", "Markah dipotong.", "Marcador cortado.", "书签已剪切。", "Đã cắt dấu trang.", "Закладка вырезана."],
    "toast_bm_copied" => ["Bookmark copied.", "Markah disalin.", "Marcador copiado.", "书签已复制。", "Đã sao chép dấu trang.", "Закладка скопирована."],
    "toast_bm_pasted" => ["Pasted bookmark(s).", "Markah ditempel.", "Marcador(es) pegado(s).", "已粘贴书签。", "Đã dán dấu trang.", "Закладки вставлены."],
    "toast_bm_added" => ["Bookmark added.", "Markah ditambahkan.", "Marcador añadido.", "书签已添加。", "Đã thêm dấu trang.", "Закладка добавлена."],
    "toast_wp_applied" => ["Custom wallpaper applied.", "Wallpaper kustom diterapkan.", "Fondo personalizado aplicado.", "已应用自定义壁纸。", "Đã áp dụng hình nền tùy chỉnh.", "Свои обои применены."],
    "toast_wp_failed" => ["Could not load the selected image file.", "Gagal memuat file gambar yang dipilih.", "No se pudo cargar la imagen seleccionada.", "无法加载所选图片文件。", "Không thể tải tệp ảnh đã chọn.", "Не удалось загрузить изображение."],
    "toast_cleared_data" => ["Cleared browsing history and site data cache.", "Riwayat penjelajahan dan cache data situs dihapus.", "Historial y caché de sitios borrados.", "已清除浏览历史和网站缓存数据。", "Đã xóa lịch sử duyệt web và bộ đệm trang.", "История и кэш сайтов очищены."],
    "toast_restart_hw" => ["Restart KryonWeb to apply hardware acceleration.", "Mulai ulang KryonWeb untuk menerapkan akselerasi perangkat keras.", "Reinicia KryonWeb para aplicar la aceleración por hardware.", "重启 KryonWeb 以应用硬件加速设置。", "Khởi động lại KryonWeb để áp dụng tăng tốc phần cứng.", "Перезапустите KryonWeb для применения ускорения."],
    "toast_smooth_on" => ["Smooth animations forced on.", "Animasi halus dipaksa aktif.", "Animaciones fluidas activadas.", "已强制开启平滑动画。", "Đã bật ép hoạt ảnh mượt.", "Плавная анимация включена."],
    "toast_smooth_win" => ["Following Windows motion setting.", "Mengikuti pengaturan gerakan Windows.", "Siguiendo los ajustes de Windows.", "已跟随 Windows 动画设置。", "Đang theo cài đặt hiệu ứng Windows.", "Используются настройки анимации Windows."],
    "toast_reduced_on" => ["Reduced motion enabled.", "Kurangi gerakan diaktifkan.", "Movimiento reducido activado.", "已启用减弱动态效果。", "Đã bật giảm chuyển động.", "Уменьшение анимации включено."],
    "toast_reduced_off" => ["Reduced motion disabled.", "Kurangi gerakan dinonaktifkan.", "Movimiento reducido desactivado.", "已关闭减弱动态效果。", "Đã tắt giảm chuyển động.", "Уменьшение анимации отключено."],
    "toast_signed_out" => ["Signed out of Google account.", "Keluar dari akun Google.", "Sesión de Google cerrada.", "已退出 Google 账号。", "Đã đăng xuất khỏi tài khoản Google.", "Выход из аккаунта Google выполнен."],
    "toast_sign_in_first" => ["Sign in with Google first to sync.", "Masuk dengan Google dulu untuk sinkronisasi.", "Inicia sesión en Google primero para sincronizar.", "请先登录 Google 账号以进行同步。", "Hãy đăng nhập Google trước để đồng bộ.", "Сначала войдите в Google для синхронизации."],
    "toast_sync_done" => ["Google Drive sync complete.", "Sinkronisasi Google Drive selesai.", "Sincronización con Google Drive completada.", "Google Drive 同步完成。", "Đã hoàn tất đồng bộ Google Drive.", "Синхронизация с Google Диском завершена."],
    "toast_no_bm_export" => ["No bookmarks to export yet.", "Belum ada markah untuk diekspor.", "Aún no hay marcadores para exportar.", "尚无书签可导出。", "Chưa có dấu trang nào để xuất.", "Нет закладок для экспорта."],
    "toast_latest_ver" => ["You are running the latest version.", "Anda sudah menggunakan versi terbaru.", "Ya tienes la última versión.", "当前已是最新版本。", "Bạn đang dùng phiên bản mới nhất.", "У вас установлена последняя версия."],
    "toast_addr_copied" => ["Address copied to clipboard.", "Alamat disalin ke papan klip.", "Dirección copiada al portapapeles.", "网址已复制到剪贴板。", "Đã sao chép địa chỉ vào bảng tạm.", "Адрес скопирован в буфер обмена."],
    "toast_autofill_ok" => ["Credentials filled on page.", "Kredensial berhasil diisikan ke halaman.", "Credenciales completadas en la página.", "已自动填充页面凭据。", "Đã tự điền thông tin đăng nhập.", "Данные для входа заполнены."],
    "toast_invalid_ext_id" => ["Invalid Chrome Web Store URL or extension ID.", "URL Chrome Web Store atau ID ekstensi tidak valid.", "URL de Chrome Web Store o ID no válidos.", "无效的 Chrome 应用商店链接或扩展 ID。", "URL Chrome Web Store hoặc ID tiện ích không hợp lệ.", "Неверный URL Chrome Web Store или ID расширения."],
    "toast_already_running" => ["KryonWeb is already running.", "KryonWeb sudah berjalan.", "KryonWeb ya está en ejecución.", "KryonWeb 已在运行中。", "KryonWeb đang chạy rồi.", "KryonWeb уже запущен."],
    "toast_welcome" => ["Welcome to KryonWeb — Fast & Secure!", "Selamat datang di KryonWeb — Cepat & Aman!", "Bienvenido a KryonWeb — ¡Rápido y seguro!", "欢迎使用 KryonWeb — 极速且安全！", "Chào mừng đến với KryonWeb — Nhanh & An toàn!", "Добро пожаловать в KryonWeb — быстро и безопасно!"],
    "toast_douse_prefix" => ["Put inactive tab(s) to sleep:", "Menidurkan tab tidak aktif:", "Pestañas inactivas dormidas:", "已休眠后台标签页数：", "Đã cho các thẻ không hoạt động ngủ:", "Усыплено неактивных вкладок:"],
    "toast_default_registered" => ["Registered KryonWeb. Choose KryonWeb in Windows Default Apps.", "KryonWeb terdaftar. Pilih KryonWeb di Default Apps Windows.", "KryonWeb registrado. Elige KryonWeb en Aplicaciones predeterminadas.", "已注册 KryonWeb，请在 Windows 默认应用中选择 KryonWeb。", "Đã đăng ký KryonWeb. Hãy chọn KryonWeb trong Ứng dụng mặc định của Windows.", "KryonWeb зарегистрирован. Выберите его в приложениях по умолчанию Windows."],
    "toast_default_unregistered" => ["Removed KryonWeb default browser registration.", "Registrasi browser default KryonWeb telah dihapus dari Registry.", "Se eliminó el registro de navegador predeterminado de KryonWeb.", "已清除 KryonWeb 默认浏览器注册项。", "Đã xóa đăng ký trình duyệt mặc định của KryonWeb.", "Регистрация KryonWeb как браузера по умолчанию удалена."],

    // Welcome Tour (4-step onboarding)
    "tour_welcome_title" => ["Welcome to KryonWeb", "Selamat datang di KryonWeb", "Bienvenido a KryonWeb", "欢迎使用 KryonWeb", "Chào mừng đến với KryonWeb", "Добро пожаловать в KryonWeb"],
    "tour_welcome_sub" => ["Fast, private, and built to stay light. Let's make it yours in a few quick steps.", "Cepat, privat, dan tetap ringan. Mari atur sesuai gaya Anda dalam beberapa langkah singkat.", "Rápido, privado y ligero. Personalízalo en unos pocos pasos.", "极速、私密、轻盈。只需几步即可打造专属体验。", "Nhanh, riêng tư và nhẹ nhàng. Hãy tùy chỉnh theo cách của bạn trong vài bước ngắn.", "Быстрый, приватный и лёгкий. Настройте браузер под себя за пару шагов."],
    "tour_choose_lang" => ["Choose your language", "Pilih bahasa Anda", "Elige tu idioma", "选择您的语言", "Chọn ngôn ngữ của bạn", "Выберите язык"],
    "tour_start" => ["Get started", "Mulai", "Comenzar", "开始", "Bắt đầu", "Начать"],
    "tour_skip" => ["Skip", "Lewati", "Omitir", "跳过", "Bỏ qua", "Пропустить"],
    "tour_back" => ["Back", "Kembali", "Atrás", "返回", "Quay lại", "Назад"],
    "tour_next" => ["Continue", "Lanjutkan", "Continuar", "继续", "Tiếp tục", "Продолжить"],
    "tour_finish" => ["Finish", "Selesai", "Finalizar", "完成", "Hoàn tất", "Готово"],
    "tour_step2_title" => ["Make it look yours", "Atur tampilan Anda", "Personaliza el aspecto", "自定义外观", "Tùy chỉnh giao diện", "Настройте внешний вид"],
    "tour_step2_sub" => ["Pick a wallpaper, accent color, and theme mode — changes apply live behind this card.", "Pilih wallpaper, warna aksen, dan mode tampilan — pratinjau langsung berubah di belakang.", "Elige un fondo, color de acento y modo — los cambios se ven al instante detrás.", "选择壁纸、主题色和明暗模式 — 背景将实时预览变化。", "Chọn hình nền, màu nhấn và chế độ sáng/tối — xem trước ngay phía sau.", "Выберите обои, акцентный цвет и режим — изменения сразу видны на фоне."],
    "tour_accent_color" => ["Accent color", "Warna aksen", "Color de acento", "主题强调色", "Màu nhấn", "Акцентный цвет"],
    "tour_step3_title" => ["Your browsing preferences", "Preferensi penjelajahan Anda", "Tus preferencias de navegación", "您的浏览偏好", "Tùy chọn duyệt web", "Предпочтения браузера"],
    "tour_step3_sub" => ["Choose how KryonWeb searches, blocks clutter, and starts up.", "Atur mesin pencari, pemblokiran iklan, pemulihan tab, dan baris markah.", "Elige tu buscador, bloqueo de anuncios, restauración de pestañas y marcadores.", "设置默认搜索引擎、广告拦截、会话恢复和书签栏。", "Chọn công cụ tìm kiếm, chặn quảng cáo, khôi phục thẻ và thanh dấu trang.", "Настройте поиск, блокировку рекламы, восстановление вкладок и закладки."],
    "tour_opt_adblock_desc" => ["Block ads and trackers automatically across websites", "Blokir iklan dan pelacak otomatis di seluruh situs", "Bloquea anuncios y rastreadores automáticamente", "自动拦截网页上的广告和追踪器", "Tự động chặn quảng cáo và trình theo dõi", "Автоматически блокировать рекламу и трекеры"],
    "tour_opt_restore_desc" => ["Reopen your previous tabs when KryonWeb starts", "Buka kembali tab sebelumnya saat KryonWeb dijalankan", "Reabre tus pestañas anteriores al iniciar KryonWeb", "启动 KryonWeb 时自动恢复上次打开的标签页", "Mở lại các thẻ trước đó khi khởi động KryonWeb", "Открывать прошлые вкладки при запуске KryonWeb"],
    "tour_opt_bmbar_desc" => ["Show your bookmarks toolbar below the address bar", "Tampilkan baris markah di bawah bilah alamat", "Muestra la barra de marcadores bajo la dirección", "在地址栏下方显示书签栏", "Hiển thị thanh dấu trang bên dưới thanh địa chỉ", "Показывать панель закладок под адресной строкой"],
    "tour_step4_title" => ["Sync your account (optional)", "Akun & sinkronisasi (opsional)", "Sincroniza tu cuenta (opcional)", "同步您的账号（可选）", "Đồng bộ tài khoản (tùy chọn)", "Аккаунт и синхронизация (необязательно)"],
    "tour_step4_sub" => ["Sign in with Google to sync bookmarks and settings, or keep everything purely offline.", "Masuk dengan Google untuk sinkronisasi markah dan pengaturan, atau gunakan sepenuhnya offline.", "Inicia sesión con Google para sincronizar, o úsalo totalmente sin conexión.", "登录 Google 账号以同步书签与设置，或完全离线使用。", "Đăng nhập Google để đồng bộ dấu trang và cài đặt, hoặc dùng hoàn toàn ngoại tuyến.", "Войдите в Google для синхронизации или используйте браузер полностью локально."],
    "tour_local_note" => ["All browsing data stays stored locally in your KryonWeb data folder. You can sign in or change any setting later.", "Seluruh data penjelajahan tersimpan lokal di folder data KryonWeb. Anda dapat masuk atau mengubah pengaturan kapan saja nanti.", "Todos tus datos se guardan localmente en la carpeta de KryonWeb. Puedes iniciar sesión o cambiar esto después.", "所有浏览数据均保存在本地 KryonWeb 数据文件夹中。您可以随时登录或更改设置。", "Mọi dữ liệu duyệt web đều lưu cục bộ trong thư mục dữ liệu KryonWeb. Bạn có thể đăng nhập hoặc đổi lại bất cứ lúc nào.", "Все данные хранятся локально в папке KryonWeb. Войти или изменить настройки можно в любой момент."],

    // Custom Right-Click Context Menus (Edit / Omnibox / WebView2)
    "ctx_undo" => ["Undo", "Urungkan", "Deshacer", "撤销", "Hoàn tác", "Отменить"],
    "ctx_cut" => ["Cut", "Potong", "Cortar", "剪切", "Cắt", "Вырезать"],
    "ctx_copy" => ["Copy", "Salin", "Copiar", "复制", "Sao chép", "Копировать"],
    "ctx_paste" => ["Paste", "Tempel", "Pegar", "粘贴", "Dán", "Вставить"],
    "ctx_paste_go" => ["Paste and go", "Tempel dan buka", "Pegar e ir", "粘贴并前往", "Dán và đi tới", "Вставить и перейти"],
    "ctx_paste_search" => ["Paste and search", "Tempel dan cari", "Pegar y buscar", "粘贴并搜索", "Dán và tìm kiếm", "Вставить и найти"],
    "ctx_delete" => ["Delete", "Hapus", "Eliminar", "删除", "Xóa", "Удалить"],
    "ctx_select_all" => ["Select all", "Pilih semua", "Seleccionar todo", "全选", "Chọn tất cả", "Выделить всё"],
    "ctx_open_link_tab" => ["Open link in new tab", "Buka tautan di tab baru", "Abrir enlace en pestaña nueva", "在新标签页中打开链接", "Mở liên kết trong thẻ mới", "Открыть ссылку в новой вкладке"],
    "ctx_open_link_ember" => ["Open link in Ember tab", "Buka tautan di tab Ember", "Abrir enlace en pestaña Ember", "在隐私标签页中打开链接", "Mở liên kết trong thẻ Ember", "Открыть ссылку в вкладке Ember"],
    "ctx_copy_link" => ["Copy link address", "Salin alamat tautan", "Copiar dirección del enlace", "复制链接地址", "Sao chép địa chỉ liên kết", "Копировать адрес ссылки"],
    "ctx_open_img_tab" => ["Open image in new tab", "Buka gambar di tab baru", "Abrir imagen en pestaña nueva", "在新标签页中打开图片", "Mở hình ảnh trong thẻ mới", "Открыть изображение в новой вкладке"],
    "ctx_copy_img_link" => ["Copy image address", "Salin alamat gambar", "Copiar dirección de imagen", "复制图片地址", "Sao chép địa chỉ hình ảnh", "Копировать адрес изображения"],
    "ctx_search_sel" => ["Search web for selection", "Cari teks terpilih di web", "Buscar selección en la web", "搜索所选文字", "Tìm kiếm văn bản đã chọn", "Найти выделенное в сети"],
    "ctx_translate_sel" => ["Translate selection", "Terjemahkan pilihan", "Traducir selección", "翻译所选内容", "Dịch phần đã chọn", "Перевести выделенное"],
    "ctx_view_source" => ["View page source", "Lihat sumber halaman", "Ver código fuente", "查看网页源代码", "Xem nguồn trang", "Исходный код страницы"],
    "ctx_inspect" => ["Inspect", "Inspeksi", "Inspeccionar", "检查", "Kiểm tra", "Исследовать элемент"],
    "save_page" => ["Save page as...", "Simpan halaman sebagai...", "Guardar página como...", "另存网页为...", "Lưu trang thành...", "Сохранить страницу как..."],
    "print_page" => ["Print...", "Cetak...", "Imprimir...", "打印...", "In...", "Печать..."],
    "toast_autofill_mismatch" => ["Autofill blocked: this credential does not match the active website.", "Autofill diblokir: kredensial tidak cocok dengan situs yang sedang dibuka.", "Autocompletado bloqueado: la credencial no coincide con este sitio.", "已阻止自动填充：该凭据与当前网站不匹配。", "Đã chặn tự điền: thông tin đăng nhập không khớp trang web này.", "Автозаполнение заблокировано: учётные данные не соответствуют сайту."],
    "toast_vault_locked" => ["Password vault could not be decrypted; backup saved to avoid overwriting.", "Brankas kata sandi gagal didekripsi; cadangan disimpan agar tidak tertimpa.", "No se pudo descifrar la bóveda; se guardó una copia de seguridad.", "密码库无法解密；已保存备份以防止覆盖原数据。", "Không thể giải mã kho mật khẩu; đã tạo bản sao lưu để tránh ghi đè.", "Не удалось расшифровать хранилище паролей; создана резервная копия."],
    "warn_open_exec_title" => ["Security Warning", "Peringatan Keamanan", "Advertencia de seguridad", "安全警告", "Cảnh báo bảo mật", "Предупреждение безопасности"],
    "warn_open_exec_body" => ["This is an executable or script file. Only open it if you trust the source. Run this file now?", "Ini adalah file aplikasi atau skrip. Hanya buka jika Anda memercayai sumbernya. Jalankan file ini sekarang?", "Este es un archivo ejecutable o script. Ábrelo solo si confías en su origen. ¿Ejecutar ahora?", "这是一个可执行文件或脚本。仅在信任来源时打开。确定要立即运行吗？", "Đây là tệp thực thi hoặc tập lệnh. Chỉ mở khi bạn tin cậy nguồn tải. Chạy tệp này ngay?", "Это исполняемый файл или скрипт. Открывайте его только из надёжного источника. Запустить файл?"],
    "open_anyway" => ["Run file", "Jalankan file", "Ejecutar", "运行文件", "Chạy tệp", "Запустить"],

    // Tahap 3: Media Sniffer, Multi-Profile, Curated Extensions Catalog
    "media_detected_title" => ["Detected media", "Media terdeteksi", "Medios detectados", "检测到的媒体", "Phương tiện phát hiện", "Найденные медиа"],
    "media_scan_btn" => ["Scan page", "Pindai halaman", "Escanear página", "扫描页面", "Quét trang", "Сканировать"],
    "media_download_btn" => ["Download", "Unduh", "Descargar", "下载", "Tải xuống", "Скачать"],
    "media_copy_url" => ["Copy URL", "Salin URL", "Copiar URL", "复制链接", "Sao chép URL", "Копировать URL"],
    "media_none_detected" => ["No downloadable media detected yet.", "Belum ada media terdeteksi.", "Aún no se han detectado medios.", "暂未检测到可下载媒体。", "Chưa phát hiện phương tiện nào.", "Медиафайлы пока не обнаружены."],
    "profiles_heading" => ["Profiles", "Profil", "Perfiles", "配置文件", "Hồ sơ", "Профили"],
    "new_profile_btn" => ["New profile", "Profil baru", "Nuevo perfil", "新建配置文件", "Hồ sơ mới", "Новый профиль"],
    "open_profile_btn" => ["Open", "Buka", "Abrir", "打开", "Mở", "Открыть"],
    "active_badge" => ["Active", "Aktif", "Activo", "当前使用", "Đang dùng", "Активен"],
    "ext_catalog_title" => ["Recommended Extensions", "Ekstensi Rekomendasi", "Extensiones recomendadas", "推荐扩展", "Tiện ích đề xuất", "Рекомендуемые расширения"],
    "ext_catalog_desc" => ["One-click install directly from Chrome Web Store", "Pasang satu klik langsung dari Chrome Web Store", "Instalación en un clic desde Chrome Web Store", "直接从 Chrome 应用商店一键安装", "Cài đặt một nhấp từ Chrome Web Store", "Установка в один клик из Chrome Web Store"],
    "ext_install_btn" => ["Install", "Pasang", "Instalar", "安装", "Cài đặt", "Установить"],
    "ext_installed_badge" => ["Installed", "Terpasang", "Instalada", "已安装", "Đã cài", "Установлено"],

    // Tahap 4: Carbon Footprint (SWD v4)
    "carbon_title" => ["Carbon Footprint (SWD v4)", "Jejak Karbon (SWD v4)", "Huella de carbono (SWD v4)", "碳足迹 (SWD v4)", "Dấu chân carbon (SWD v4)", "Углеродный след (SWD v4)"],
    "carbon_emitted_suffix" => ["CO2e estimated", "estimasi CO2e", "CO2e estimado", "预估 CO2e", "ước tính CO2e", "оценка CO2e"],
    "carbon_saved_prefix" => ["Shield saved", "Shield menghemat", "Escudo ahorró", "护盾已节省", "Lá chắn tiết kiệm", "Щит сэкономил"],
    "carbon_pages_word" => ["pages", "halaman", "páginas", "个页面", "trang", "страниц"],
    "carbon_reset_btn" => ["Reset", "Reset", "Restablecer", "重置", "Đặt lại", "Сбросить"],
    "carbon_history_title" => ["30-Day History", "Riwayat 30 Hari", "Historial de 30 días", "30 天历史", "Lịch sử 30 ngày", "История за 30 дней"],
    "carbon_today_label" => ["Today", "Hari ini", "Hoy", "今天", "Hôm nay", "Сегодня"],
    "carbon_peak_label" => ["Peak", "Puncak", "Pico", "峰值", "Đỉnh", "Пик"],
    "carbon_no_history" => ["No daily data recorded yet", "Belum ada data harian", "Sin datos diarios aún", "暂无每日数据", "Chưa có dữ liệu hàng ngày", "Данных по дням пока нет"],
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_keys_have_all_twelve_languages() {
        assert_eq!(ALL_LANGS.len(), 12);
        let mut missing = Vec::new();
        for key in ALL_KEYS {
            for &lang in ALL_LANGS {
                let text = tr(lang, key);
                if text.is_empty() {
                    missing.push(format!("{key}:{}", lang.code()));
                }
            }
        }
        assert!(missing.is_empty(), "missing translations: {missing:?}");
    }

    #[test]
    fn all_referenced_tr_keys_exist() {
        let src_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut missing = Vec::new();
        for entry in std::fs::read_dir(&src_dir).expect("read src dir").flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("rs") {
                continue;
            }
            let Ok(content) = std::fs::read_to_string(&path) else {
                continue;
            };
            let mut rest = content.as_str();
            while let Some(pos) = rest.find("tr(") {
                // Ensure `tr(` is not part of a longer identifier like `str(` or `attr(`
                let prev_is_ident = pos > 0
                    && rest.as_bytes()[pos - 1]
                        .is_ascii_alphanumeric()
                    || (pos > 0 && rest.as_bytes()[pos - 1] == b'_');
                rest = &rest[pos + 3..];
                if prev_is_ident {
                    continue;
                }
                let Some(comma) = rest.find(',') else { break };
                let after_comma = rest[comma + 1..].trim_start();
                if let Some(quoted) = after_comma.strip_prefix('"') {
                    if let Some(end_q) = quoted.find('"') {
                        let key = &quoted[..end_q];
                        if !key.is_empty() && !ALL_KEYS.contains(&key) {
                            missing.push(format!(
                                "{}: {key}",
                                path.file_name().unwrap().to_string_lossy()
                            ));
                        }
                    }
                }
            }
        }
        assert!(
            missing.is_empty(),
            "Undefined i18n keys referenced in src/*.rs: {missing:?}"
        );
    }

    #[test]
    fn lang_round_trip_and_webview_locale() {
        for &lang in ALL_LANGS {
            assert_eq!(Lang::from_code(lang.code()), lang);
            assert!(!lang.webview_locale().is_empty());
        }
        assert_eq!(Lang::Zh.webview_locale(), "zh-CN");
        assert_eq!(Lang::Ja.webview_locale(), "ja-JP");
        assert_eq!(Lang::Ko.webview_locale(), "ko-KR");
        assert_eq!(Lang::De.webview_locale(), "de-DE");
        assert_eq!(Lang::Fr.webview_locale(), "fr-FR");
        assert_eq!(Lang::Pt.webview_locale(), "pt-BR");
        assert_eq!(Lang::Ar.webview_locale(), "ar-SA");
        assert_eq!(Lang::from_code("ar"), Lang::Ar);
        assert!(Lang::Ar.is_rtl());
        assert!(!Lang::En.is_rtl());
        assert!(!Lang::Id.is_rtl());
        assert_eq!(Lang::from_code("unknown"), Lang::En);
    }
}
