#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[allow(dead_code)]
#[path = "../../src/theme.rs"]
mod theme;
#[allow(dead_code)]
#[path = "../../src/svg_icon.rs"]
mod svg_icon;
#[allow(dead_code)]
#[path = "../../src/gfx.rs"]
mod gfx;
#[allow(dead_code)]
#[path = "../../src/brand_ui.rs"]
mod brand_ui;
mod work;

use brand_ui::{
    draw_aurora_backdrop, draw_floating_particles, draw_hero_logo_with_ring, draw_lang_pills,
    draw_pill_button, draw_toggle_pill, ease_out_cubic, lerp_rgb, measure_text_width,
    rect_contains, rect_xywh, scale_dpi, AuroraStyle, ButtonStyle, HeroRingMode, LangPillAlign,
    CYAN, DANGER, DANGER_WARM, ORANGE, VIOLET,
};
use gfx::{
    create_ui_font, draw_text_centered, draw_text_wrapped, Canvas, DoubleBuffer, GdiPlusGuard,
    GfxAssets,
};
use std::cell::RefCell;
use std::mem;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Instant;
use theme::{Rgb, THEMES};
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE,
    DWMWCP_ROUND,
};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, DeleteObject, EndPaint, InvalidateRect, FW_BOLD, FW_SEMIBOLD, HDC, HFONT, HGDIOBJ,
    PAINTSTRUCT,
};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{
    GetDpiForSystem, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VIRTUAL_KEY, VK_ESCAPE, VK_RETURN,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW,
    GetSystemMetrics, KillTimer, LoadCursorW, LoadIconW, MessageBoxW, PostMessageW,
    PostQuitMessage, RegisterClassExW, SendMessageW, SetCursor, SetForegroundWindow, SetTimer,
    SetWindowPos, ShowWindow, TranslateMessage, CS_DROPSHADOW, CS_HREDRAW, CS_VREDRAW, HTCAPTION,
    HTCLIENT, IDC_ARROW, IDC_HAND, IDYES, MB_ICONERROR, MB_ICONINFORMATION, MB_ICONQUESTION, MB_OK,
    MB_YESNO, MSG, SM_CXSCREEN, SM_CYSCREEN, SWP_NOACTIVATE, SWP_NOZORDER, SW_SHOW, WM_CLOSE,
    WM_DESTROY, WM_DPICHANGED, WM_ERASEBKGND, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP,
    WM_MOUSEMOVE, WM_NCLBUTTONDOWN, WM_PAINT, WM_SETCURSOR, WM_TIMER, WNDCLASSEXW,
    WS_EX_APPWINDOW, WS_MINIMIZEBOX, WS_POPUP, WS_SYSMENU,
};
use work::{InstallOutcome, UninstallOutcome, WorkStep};

const WIN_W: i32 = 740;
const WIN_H: i32 = 476;
const TIMER_ANIM: usize = 1;
const WM_MOUSELEAVE: u32 = 0x02A3;
const ICON_CLOSE_SVG: &str = include_str!("../../assets/icons/cancel-01.svg");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Lang {
    En,
    Id,
    Es,
    Zh,
    Vi,
    Ru,
}

const ALL_LANGS: &[Lang] = &[Lang::En, Lang::Id, Lang::Es, Lang::Zh, Lang::Vi, Lang::Ru];
const LANG_LABELS: &[&str] = &["EN", "ID", "ES", "ZH", "VI", "RU"];

impl Lang {
    fn from_code(code: &str) -> Self {
        match code.trim().to_ascii_lowercase().as_str() {
            "id" => Lang::Id,
            "es" => Lang::Es,
            "zh" | "zh-cn" => Lang::Zh,
            "vi" => Lang::Vi,
            "ru" => Lang::Ru,
            _ => Lang::En,
        }
    }

    fn idx(self) -> usize {
        match self {
            Lang::En => 0,
            Lang::Id => 1,
            Lang::Es => 2,
            Lang::Zh => 3,
            Lang::Vi => 4,
            Lang::Ru => 5,
        }
    }
}

fn t(lang: Lang, key: &str) -> &'static str {
    let row: [&str; 6] = match key {
        "install_title" => [
            "Install KryonWeb",
            "Pasang KryonWeb",
            "Instalar KryonWeb",
            "安装 KryonWeb",
            "Cài đặt KryonWeb",
            "Установка KryonWeb",
        ],
        "reinstall_title" => [
            "Update or Reinstall KryonWeb",
            "Perbarui atau Pasang Ulang KryonWeb",
            "Actualizar o reinstalar KryonWeb",
            "更新或重新安装 KryonWeb",
            "Cập nhật hoặc cài lại KryonWeb",
            "Обновить или переустановить KryonWeb",
        ],
        "install_sub" => [
            "Fast & secure lightweight browser — per-user install, no admin required",
            "Browser ringan cepat & aman — instalasi per-pengguna tanpa admin",
            "Navegador ligero, rápido y seguro — instalación por usuario sin admin",
            "轻量极速且安全的浏览器 — 仅当前用户安装，无需管理员权限",
            "Trình duyệt nhẹ nhanh & an toàn — cài theo người dùng, không cần admin",
            "Быстрый и лёгкий браузер — установка для пользователя без прав администратора",
        ],
        "uninstall_title" => [
            "Uninstall KryonWeb",
            "Copot KryonWeb",
            "Desinstalar KryonWeb",
            "卸载 KryonWeb",
            "Gỡ cài đặt KryonWeb",
            "Удаление KryonWeb",
        ],
        "uninstall_sub" => [
            "Removes KryonWeb binaries, shortcuts, and Windows registration",
            "Menghapus biner KryonWeb, pintasan, dan registrasi Windows",
            "Elimina los archivos, accesos directos y registro de KryonWeb",
            "将移除 KryonWeb 程序文件、快捷方式和 Windows 注册项",
            "Gỡ bỏ tệp ứng dụng, lối tắt và đăng ký Windows của KryonWeb",
            "Удалит файлы KryonWeb, ярлыки и записи регистрации Windows",
        ],
        "data_safe_note" => [
            "Your browsing data folder will be kept safe unless you delete it manually.",
            "Folder data penjelajahan Anda tetap aman kecuali dihapus secara manual.",
            "Tu carpeta de datos de navegación se mantendrá intacta.",
            "您的浏览数据文件夹将被安全保留，除非您手动删除。",
            "Thư mục dữ liệu duyệt web của bạn vẫn được giữ an toàn.",
            "Папка с вашими данными браузера останется нетронутой.",
        ],
        "opt_desktop" => [
            "Desktop shortcut",
            "Pintasan Desktop",
            "Acceso en el escritorio",
            "桌面快捷方式",
            "Lối tắt màn hình nền",
            "Ярлык на рабочем столе",
        ],
        "opt_start_menu" => [
            "Start Menu shortcut",
            "Pintasan Menu Start",
            "Acceso en menú Inicio",
            "开始菜单快捷方式",
            "Lối tắt Start Menu",
            "Ярлык в меню Пуск",
        ],
        "btn_install" => ["Install", "Pasang", "Instalar", "安装", "Cài đặt", "Установить"],
        "btn_uninstall" => ["Uninstall", "Copot", "Desinstalar", "卸载", "Gỡ cài đặt", "Удалить"],
        "btn_cancel" => ["Cancel", "Batal", "Cancelar", "取消", "Hủy", "Отмена"],
        "btn_launch" => [
            "Launch KryonWeb",
            "Buka KryonWeb",
            "Abrir KryonWeb",
            "启动 KryonWeb",
            "Mở KryonWeb",
            "Запустить KryonWeb",
        ],
        "btn_close" => ["Close", "Tutup", "Cerrar", "关闭", "Đóng", "Закрыть"],
        "btn_retry" => ["Retry", "Coba lagi", "Reintentar", "重试", "Thử lại", "Повторить"],
        "working_install" => [
            "Installing KryonWeb...",
            "Memasang KryonWeb...",
            "Instalando KryonWeb...",
            "正在安装 KryonWeb...",
            "Đang cài đặt KryonWeb...",
            "Установка KryonWeb...",
        ],
        "working_uninstall" => [
            "Uninstalling KryonWeb...",
            "Mencopot KryonWeb...",
            "Desinstalando KryonWeb...",
            "正在卸载 KryonWeb...",
            "Đang gỡ cài đặt KryonWeb...",
            "Удаление KryonWeb...",
        ],
        "done_install_title" => [
            "KryonWeb is ready",
            "KryonWeb siap digunakan",
            "KryonWeb está listo",
            "KryonWeb 已准备就绪",
            "KryonWeb đã sẵn sàng",
            "KryonWeb готов к работе",
        ],
        "done_install_sub" => [
            "Installation completed cleanly in your user folder.",
            "Pemasangan selesai dengan bersih di folder pengguna Anda.",
            "La instalación finalizó correctamente en tu carpeta de usuario.",
            "已成功安装到当前用户目录。",
            "Cài đặt hoàn tất trong thư mục người dùng của bạn.",
            "Установка успешно завершена в папке пользователя.",
        ],
        "done_uninstall_title" => [
            "KryonWeb has been removed",
            "KryonWeb telah dicopot",
            "KryonWeb ha sido desinstalado",
            "KryonWeb 已卸载",
            "Đã gỡ cài đặt KryonWeb",
            "KryonWeb удалён",
        ],
        "done_uninstall_sub" => [
            "Application binaries, shortcuts, and registry entries were removed.",
            "Biner aplikasi, pintasan, dan entri registry telah dibersihkan.",
            "Se eliminaron los archivos, accesos directos y entradas del registro.",
            "程序文件、快捷方式及注册表项已清理完成。",
            "Đã xóa tệp ứng dụng, lối tắt và các mục registry.",
            "Файлы приложения, ярлыки и записи реестра очищены.",
        ],
        "data_kept_prefix" => [
            "User data kept at:",
            "Data pengguna disimpan di:",
            "Datos conservados en:",
            "用户数据保留于：",
            "Dữ liệu người dùng giữ tại:",
            "Данные сохранены в:",
        ],
        "failed_install_title" => [
            "Installation failed",
            "Pemasangan gagal",
            "Error de instalación",
            "安装失败",
            "Cài đặt thất bại",
            "Ошибка установки",
        ],
        "failed_uninstall_title" => [
            "Uninstall failed",
            "Pencopotan gagal",
            "Error al desinstalar",
            "卸载失败",
            "Gỡ cài đặt thất bại",
            "Ошибка удаления",
        ],
        "step_preparing" => [
            "Preparing installation folder...",
            "Menyiapkan folder pemasangan...",
            "Preparando carpeta de instalación...",
            "正在准备安装目录...",
            "Đang chuẩn bị thư mục cài đặt...",
            "Подготовка папки установки...",
        ],
        "step_writing" => [
            "Writing KryonWeb executable...",
            "Menulis biner KryonWeb...",
            "Copiando ejecutable de KryonWeb...",
            "正在写入 KryonWeb 程序...",
            "Đang ghi tệp thực thi KryonWeb...",
            "Запись исполняемого файла KryonWeb...",
        ],
        "step_shortcuts" => [
            "Creating shortcuts...",
            "Membuat pintasan...",
            "Creando accesos directos...",
            "正在创建快捷方式...",
            "Đang tạo lối tắt...",
            "Создание ярлыков...",
        ],
        "step_registering" => [
            "Registering KryonWeb with Windows...",
            "Mendaftarkan KryonWeb di Windows...",
            "Registrando KryonWeb en Windows...",
            "正在向 Windows 注册 KryonWeb...",
            "Đang đăng ký KryonWeb với Windows...",
            "Регистрация KryonWeb в Windows...",
        ],
        "step_removing_files" => [
            "Removing application binaries...",
            "Menghapus file aplikasi...",
            "Eliminando archivos de la aplicación...",
            "正在移除应用程序文件...",
            "Đang xóa tệp ứng dụng...",
            "Удаление файлов приложения...",
        ],
        "step_removing_shortcuts" => [
            "Removing shortcuts...",
            "Menghapus pintasan...",
            "Eliminando accesos directos...",
            "正在移除快捷方式...",
            "Đang xóa lối tắt...",
            "Удаление ярлыков...",
        ],
        "step_cleaning_registry" => [
            "Cleaning Windows registry entries...",
            "Membersihkan entri registry Windows...",
            "Limpiando entradas del registro...",
            "正在清理 Windows 注册表项...",
            "Đang dọn dẹp registry Windows...",
            "Очистка записей реестра Windows...",
        ],
        "step_finished" => [
            "Finalizing...",
            "Menyelesaikan...",
            "Finalizando...",
            "正在完成...",
            "Đang hoàn tất...",
            "Завершение...",
        ],
        "footer_per_user" => [
            "Per-user setup",
            "Pemasangan per-pengguna",
            "Instalación por usuario",
            "当前用户安装",
            "Cài theo người dùng",
            "Для текущего пользователя",
        ],
        _ => ["", "", "", "", "", ""],
    };
    row[lang.idx()]
}

fn step_label(lang: Lang, step: WorkStep) -> &'static str {
    match step {
        WorkStep::PreparingFolder => t(lang, "step_preparing"),
        WorkStep::WritingBinary => t(lang, "step_writing"),
        WorkStep::CreatingShortcuts => t(lang, "step_shortcuts"),
        WorkStep::RegisteringSystem => t(lang, "step_registering"),
        WorkStep::RemovingFiles => t(lang, "step_removing_files"),
        WorkStep::RemovingShortcuts => t(lang, "step_removing_shortcuts"),
        WorkStep::CleaningRegistry => t(lang, "step_cleaning_registry"),
        WorkStep::Finished => t(lang, "step_finished"),
    }
}

fn detect_initial_lang() -> Lang {
    let cfg_path = work::data_dir().join("config.json");
    if let Ok(raw) = std::fs::read_to_string(cfg_path) {
        if let Some(after) = raw.split("\"language\"").nth(1) {
            if let Some(val) = after.split('"').nth(1) {
                return Lang::from_code(val);
            }
        }
    }
    Lang::En
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Install,
    Uninstall,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Page {
    Ready,
    Working,
    Done,
    Failed(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hit {
    Close,
    Lang(usize),
    OptDesktop,
    OptStartMenu,
    Primary,
    Secondary,
}

enum WorkerMsg {
    Progress(f32, WorkStep),
    InstallDone(Result<InstallOutcome, String>),
    UninstallDone(Result<UninstallOutcome, String>),
}

struct SetupState {
    hwnd: HWND,
    dpi: u32,
    mode: Mode,
    page: Page,
    lang: Lang,
    already_installed: Option<String>,
    create_desktop: bool,
    create_start_menu: bool,
    born: Instant,
    phase_since: Instant,
    goal_progress: f32,
    shown_progress: f32,
    current_step: WorkStep,
    pending_install: Option<Result<InstallOutcome, String>>,
    pending_uninstall: Option<Result<UninstallOutcome, String>>,
    installed_exe: Option<PathBuf>,
    uninstall_result: Option<UninstallOutcome>,
    tx: Sender<WorkerMsg>,
    rx: Receiver<WorkerMsg>,
    hits: Vec<(RECT, Hit)>,
    hover: Option<Hit>,
    hover_blend: f32,
    tracking_mouse: bool,
    assets: GfxAssets,
    font_head: HFONT,
    font_pct: HFONT,
}

impl Drop for SetupState {
    fn drop(&mut self) {
        unsafe {
            for f in [&mut self.font_head, &mut self.font_pct] {
                if !f.is_invalid() {
                    let _ = DeleteObject(HGDIOBJ(f.0));
                    *f = HFONT::default();
                }
            }
        }
    }
}

thread_local! {
    static SETUP: RefCell<Option<SetupState>> = const { RefCell::new(None) };
}

fn with_state<R>(f: impl FnOnce(&mut SetupState) -> R) -> Option<R> {
    SETUP.with(|cell| {
        cell.try_borrow_mut()
            .ok()
            .and_then(|mut guard| guard.as_mut().map(f))
    })
}

impl SetupState {
    fn s(&self, v: i32) -> i32 {
        scale_dpi(v, self.dpi)
    }

    fn sf(&self, v: i32) -> f32 {
        self.s(v) as f32
    }

    fn hit_at(&self, x: i32, y: i32) -> Option<Hit> {
        self.hits
            .iter()
            .rev()
            .find(|(r, _)| rect_contains(r, x, y))
            .map(|(_, h)| *h)
    }

    fn start_work(&mut self) {
        self.page = Page::Working;
        self.phase_since = Instant::now();
        self.goal_progress = 0.08;
        self.shown_progress = 0.0;
        self.pending_install = None;
        self.pending_uninstall = None;
        self.hover = None;
        self.current_step = match self.mode {
            Mode::Install => WorkStep::PreparingFolder,
            Mode::Uninstall => WorkStep::RemovingFiles,
        };

        let tx = self.tx.clone();
        let mode = self.mode;
        let desktop = self.create_desktop;
        let start_menu = self.create_start_menu;

        std::thread::spawn(move || match mode {
            Mode::Install => {
                let res = work::install(desktop, start_menu, |p, step| {
                    let _ = tx.send(WorkerMsg::Progress(p, step));
                });
                let _ = tx.send(WorkerMsg::InstallDone(res));
            }
            Mode::Uninstall => {
                let res = work::uninstall(|p, step| {
                    let _ = tx.send(WorkerMsg::Progress(p, step));
                });
                let _ = tx.send(WorkerMsg::UninstallDone(res));
            }
        });
    }

    fn quit(&self) {
        unsafe {
            let _ = PostMessageW(Some(self.hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
        }
    }

    fn launch_and_quit(&self) {
        if let Some(ref exe) = self.installed_exe {
            work::launch_installed_app(exe);
        }
        self.quit();
    }

    fn tick(&mut self) {
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                WorkerMsg::Progress(p, step) => {
                    self.goal_progress = p.clamp(self.goal_progress, 1.0);
                    self.current_step = step;
                }
                WorkerMsg::InstallDone(res) => {
                    if res.is_ok() {
                        self.goal_progress = 1.0;
                        self.current_step = WorkStep::Finished;
                    }
                    self.pending_install = Some(res);
                }
                WorkerMsg::UninstallDone(res) => {
                    if res.is_ok() {
                        self.goal_progress = 1.0;
                        self.current_step = WorkStep::Finished;
                    }
                    self.pending_uninstall = Some(res);
                }
            }
        }

        if self.page == Page::Working {
            let step_inc = ((self.goal_progress - self.shown_progress) * 0.14).max(0.018);
            self.shown_progress = (self.shown_progress + step_inc).min(self.goal_progress);

            let install_failed = matches!(self.pending_install, Some(Err(_)));
            let uninstall_failed = matches!(self.pending_uninstall, Some(Err(_)));

            if install_failed || (self.shown_progress >= 0.999 && self.pending_install.is_some()) {
                if let Some(res) = self.pending_install.take() {
                    match res {
                        Ok(out) => {
                            self.installed_exe = Some(out.exe_path);
                            self.shown_progress = 1.0;
                            self.page = Page::Done;
                        }
                        Err(err) => self.page = Page::Failed(err),
                    }
                    self.phase_since = Instant::now();
                }
            } else if uninstall_failed
                || (self.shown_progress >= 0.999 && self.pending_uninstall.is_some())
            {
                if let Some(res) = self.pending_uninstall.take() {
                    match res {
                        Ok(out) => {
                            self.uninstall_result = Some(out);
                            self.shown_progress = 1.0;
                            self.page = Page::Done;
                        }
                        Err(err) => self.page = Page::Failed(err),
                    }
                    self.phase_since = Instant::now();
                }
            }
        }

        self.hover_blend = if self.hover.is_some() {
            (self.hover_blend + 0.16).min(1.0)
        } else {
            0.0
        };

        unsafe {
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }

    fn on_click(&mut self, hit: Hit) {
        match hit {
            Hit::Close => {
                if self.page != Page::Working {
                    self.quit();
                }
            }
            Hit::Lang(i) => {
                if let Some(&l) = ALL_LANGS.get(i) {
                    self.lang = l;
                }
            }
            Hit::OptDesktop => self.create_desktop = !self.create_desktop,
            Hit::OptStartMenu => self.create_start_menu = !self.create_start_menu,
            Hit::Primary => match (&self.page, self.mode) {
                (Page::Ready | Page::Failed(_), _) => self.start_work(),
                (Page::Done, Mode::Install) => self.launch_and_quit(),
                (Page::Done, Mode::Uninstall) => self.quit(),
                (Page::Working, _) => {}
            },
            Hit::Secondary => {
                if self.page != Page::Working {
                    self.quit();
                }
            }
        }
        unsafe {
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }

    fn paint(&mut self, target_hdc: HDC) {
        let th = THEMES[0];
        let w = self.s(WIN_W);
        let h = self.s(WIN_H);
        let Some(buf) = DoubleBuffer::new(target_hdc, w, h) else {
            return;
        };
        let hdc = buf.hdc();
        let Some(canvas) = Canvas::from_hdc(hdc) else {
            return;
        };

        self.hits.clear();
        let elapsed = self.born.elapsed().as_secs_f32();
        let wf = w as f32;
        let hf = h as f32;
        let cx = w / 2;
        let cxf = cx as f32;
        let all = rect_xywh(0, 0, w, h);

        let energy = match (self.mode, &self.page) {
            (Mode::Install, Page::Ready | Page::Failed(_)) => 0.22,
            (Mode::Install, Page::Working) => 0.22 + 0.78 * self.shown_progress,
            (Mode::Install, Page::Done) => 1.0,
            (Mode::Uninstall, Page::Ready | Page::Failed(_)) => 0.72,
            (Mode::Uninstall, Page::Working) => 0.72 * (1.0 - self.shown_progress),
            (Mode::Uninstall, Page::Done) => 0.08,
        };
        let is_err = matches!(self.page, Page::Failed(_));
        let aurora_style = if is_err {
            AuroraStyle::Error
        } else if self.mode == Mode::Uninstall {
            AuroraStyle::Uninstall
        } else {
            AuroraStyle::Brand
        };
        let brightness = ease_out_cubic(elapsed / 0.85);

        // 1. Latar & partikel bersama dari brand_ui
        draw_aurora_backdrop(&canvas, all, self.dpi, &th, aurora_style, elapsed, energy, brightness);
        let particle_count = 14 + (energy * 28.0) as u32;
        draw_floating_particles(
            &canvas,
            all,
            self.dpi,
            elapsed,
            energy,
            particle_count,
            brightness,
            self.mode == Mode::Uninstall,
        );

        canvas.fill_linear_gradient_rect(0.0, 0.0, wf * 0.55, self.sf(2), CYAN, 220, VIOLET, 220, 0);
        canvas.fill_linear_gradient_rect(wf * 0.55, 0.0, wf * 0.45, self.sf(2), VIOLET, 220, ORANGE, 200, 0);
        canvas.stroke_round_rect(0.5, 0.5, wf - 1.0, hf - 1.0, self.sf(10), 1.0, th.border, 220);

        // 2. Pill bahasa (kiri atas) & tombol tutup (kanan atas)
        if self.page == Page::Ready {
            let hovered_lang = match self.hover {
                Some(Hit::Lang(i)) => Some(i),
                _ => None,
            };
            let lang_hits = draw_lang_pills(
                &canvas,
                hdc,
                &self.assets,
                &th,
                self.dpi,
                LANG_LABELS,
                self.lang.idx(),
                hovered_lang,
                self.hover_blend,
                LangPillAlign::Left { x: self.s(18), y: self.s(16) },
                1.0,
            );
            for (rc, i) in lang_hits {
                self.hits.push((rc, Hit::Lang(i)));
            }
        }

        if self.page != Page::Working {
            let csz = self.s(32);
            let crc = rect_xywh(w - self.s(16) - csz, self.s(14), csz, csz);
            let g = if self.hover == Some(Hit::Close) { self.hover_blend } else { 0.0 };
            let bg = lerp_rgb(th.card_bg, DANGER, g);
            canvas.fill_round_rect(
                crc.left as f32,
                crc.top as f32,
                csz as f32,
                csz as f32,
                (csz as f32) * 0.5,
                bg,
                (145.0 + g * 100.0) as u8,
            );
            canvas.draw_hugeicon(
                ICON_CLOSE_SVG,
                (crc.left + crc.right) as f32 * 0.5,
                (crc.top + crc.bottom) as f32 * 0.5,
                self.sf(13),
                (1.5 * self.dpi as f32 / 96.0).max(1.2),
                if g > 0.1 { Rgb::new(0xFF, 0xFF, 0xFF) } else { th.text_muted },
                245,
                false,
            );
            self.hits.push((crc, Hit::Close));
        }

        // 3. Logo bola pita + ring bersama dari brand_ui
        let ring_mode = if is_err {
            HeroRingMode::Error
        } else if self.page == Page::Working || self.page == Page::Done {
            let done_wave = if self.page == Page::Done {
                Some(self.phase_since.elapsed().as_secs_f32() / 0.95)
            } else {
                None
            };
            HeroRingMode::Progress {
                pct: if self.page == Page::Done { 1.0 } else { self.shown_progress },
                uninstall: self.mode == Mode::Uninstall,
                done_wave,
            }
        } else {
            HeroRingMode::IdleOrbit {
                elapsed,
                uninstall: self.mode == Mode::Uninstall,
            }
        };

        draw_hero_logo_with_ring(
            &canvas,
            &self.assets,
            &th,
            self.dpi,
            cxf,
            self.sf(146),
            92,
            66,
            (elapsed - 0.05) / 0.55,
            energy,
            elapsed,
            ring_mode,
            self.page == Page::Done,
        );

        // 4. Judul, subjudul & status
        let content_fade = ease_out_cubic((elapsed - 0.12) / 0.45);
        let slide_y = ((1.0 - content_fade) * self.sf(14)) as i32;
        let title_col = lerp_rgb(th.window_bg, th.text_primary, content_fade);
        let sub_col = lerp_rgb(th.window_bg, th.text_muted, content_fade);

        let (title, sub) = match (&self.page, self.mode) {
            (Page::Ready, Mode::Install) => {
                let heading = if self.already_installed.is_some() {
                    t(self.lang, "reinstall_title")
                } else {
                    t(self.lang, "install_title")
                };
                (heading.to_string(), t(self.lang, "install_sub").to_string())
            }
            (Page::Ready, Mode::Uninstall) => (
                t(self.lang, "uninstall_title").to_string(),
                t(self.lang, "uninstall_sub").to_string(),
            ),
            (Page::Working, Mode::Install) => (
                t(self.lang, "working_install").to_string(),
                step_label(self.lang, self.current_step).to_string(),
            ),
            (Page::Working, Mode::Uninstall) => (
                t(self.lang, "working_uninstall").to_string(),
                step_label(self.lang, self.current_step).to_string(),
            ),
            (Page::Done, Mode::Install) => (
                t(self.lang, "done_install_title").to_string(),
                t(self.lang, "done_install_sub").to_string(),
            ),
            (Page::Done, Mode::Uninstall) => (
                t(self.lang, "done_uninstall_title").to_string(),
                t(self.lang, "done_uninstall_sub").to_string(),
            ),
            (Page::Failed(_), Mode::Install) => (t(self.lang, "failed_install_title").to_string(), String::new()),
            (Page::Failed(_), Mode::Uninstall) => (t(self.lang, "failed_uninstall_title").to_string(), String::new()),
        };

        draw_text_centered(
            hdc,
            self.font_head,
            &title,
            rect_xywh(self.s(28), self.s(236) + slide_y, w - self.s(56), self.s(36)),
            title_col,
        );

        match &self.page {
            Page::Failed(err_msg) => {
                let err_box = rect_xywh(self.s(56), self.s(278) + slide_y, w - self.s(112), self.s(76));
                canvas.fill_round_rect(
                    err_box.left as f32,
                    err_box.top as f32,
                    (err_box.right - err_box.left) as f32,
                    (err_box.bottom - err_box.top) as f32,
                    self.sf(10),
                    th.card_bg,
                    220,
                );
                canvas.stroke_round_rect(
                    err_box.left as f32 + 0.5,
                    err_box.top as f32 + 0.5,
                    (err_box.right - err_box.left) as f32 - 1.0,
                    (err_box.bottom - err_box.top) as f32 - 1.0,
                    self.sf(10),
                    1.0,
                    DANGER,
                    160,
                );
                let inner = RECT {
                    left: err_box.left + self.s(14),
                    top: err_box.top + self.s(10),
                    right: err_box.right - self.s(14),
                    bottom: err_box.bottom - self.s(10),
                };
                draw_text_wrapped(hdc, self.assets.font_ui_sm, err_msg, inner, th.text_primary);
            }
            Page::Working => {
                let pct_txt = format!("{:.0}%", (self.shown_progress * 100.0).clamp(0.0, 100.0));
                draw_text_centered(
                    hdc,
                    self.font_pct,
                    &pct_txt,
                    rect_xywh(self.s(28), self.s(278) + slide_y, w - self.s(56), self.s(28)),
                    if self.mode == Mode::Uninstall { DANGER_WARM } else { CYAN },
                );
                draw_text_centered(
                    hdc,
                    self.assets.font_ui_sm,
                    &sub,
                    rect_xywh(self.s(36), self.s(310) + slide_y, w - self.s(72), self.s(24)),
                    sub_col,
                );
                let bar_w = self.s(360);
                let bar_h = self.s(6);
                let bx = cx - bar_w / 2;
                let by = self.s(348);
                canvas.fill_round_rect(bx as f32, by as f32, bar_w as f32, bar_h as f32, 3.0, th.border, 220);
                let fill_w = (bar_w as f32 * self.shown_progress.clamp(0.02, 1.0)).max(6.0);
                let (c1, c2) = if self.mode == Mode::Uninstall { (VIOLET, DANGER_WARM) } else { (CYAN, VIOLET) };
                canvas.fill_linear_gradient_round_rect(bx as f32, by as f32, fill_w, bar_h as f32, 3.0, c1, 255, c2, 255, false);
            }
            _ => {
                draw_text_centered(
                    hdc,
                    self.assets.font_ui_sm,
                    &sub,
                    rect_xywh(self.s(32), self.s(276) + slide_y, w - self.s(64), self.s(24)),
                    sub_col,
                );
                let info_line = match (&self.page, self.mode) {
                    (Page::Ready, Mode::Install) | (Page::Done, Mode::Install) => {
                        work::install_dir().to_string_lossy().to_string()
                    }
                    (Page::Ready, Mode::Uninstall) => t(self.lang, "data_safe_note").to_string(),
                    (Page::Done, Mode::Uninstall) => self
                        .uninstall_result
                        .as_ref()
                        .filter(|out| out.data_preserved)
                        .map(|out| format!("{} {}", t(self.lang, "data_kept_prefix"), out.data_dir.display()))
                        .unwrap_or_default(),
                    _ => String::new(),
                };
                if !info_line.is_empty() {
                    draw_text_centered(
                        hdc,
                        self.assets.font_badge,
                        &info_line,
                        rect_xywh(self.s(36), self.s(302) + slide_y, w - self.s(72), self.s(22)),
                        if self.mode == Mode::Uninstall && self.page == Page::Ready { ORANGE } else { CYAN },
                    );
                }
            }
        }

        // 5. Opsi & tombol aksi (memakai draw_toggle_pill & draw_pill_button dari brand_ui)
        if content_fade > 0.35 {
            let btn_h = self.s(42);
            let btn_y = self.s(386);
            let hover_for = |h: Hit, cur: Option<Hit>, blend: f32| {
                if cur == Some(h) { blend } else { 0.0 }
            };
            match (&self.page, self.mode) {
                (Page::Ready, Mode::Install) => {
                    let lbl_d = t(self.lang, "opt_desktop");
                    let lbl_s = t(self.lang, "opt_start_menu");
                    let dw = (measure_text_width(hdc, self.assets.font_ui_sm, lbl_d) + self.s(54)).max(self.s(154));
                    let sw = (measure_text_width(hdc, self.assets.font_ui_sm, lbl_s) + self.s(54)).max(self.s(164));
                    let gap = self.s(12);
                    let ox = cx - (dw + sw + gap) / 2;
                    let oy = self.s(334);
                    let oh = self.s(36);
                    let drc = rect_xywh(ox, oy, dw, oh);
                    let src = rect_xywh(ox + dw + gap, oy, sw, oh);
                    draw_toggle_pill(
                        &canvas, hdc, &self.assets, &th, self.dpi, drc, lbl_d, None,
                        self.create_desktop, hover_for(Hit::OptDesktop, self.hover, self.hover_blend), 1.0,
                    );
                    draw_toggle_pill(
                        &canvas, hdc, &self.assets, &th, self.dpi, src, lbl_s, None,
                        self.create_start_menu, hover_for(Hit::OptStartMenu, self.hover, self.hover_blend), 1.0,
                    );
                    self.hits.push((drc, Hit::OptDesktop));
                    self.hits.push((src, Hit::OptStartMenu));

                    let pw = self.s(180);
                    let cw = self.s(132);
                    let bgap = self.s(12);
                    let bx = cx - (pw + cw + bgap) / 2;
                    let prc = rect_xywh(bx, btn_y, pw, btn_h);
                    let crc = rect_xywh(bx + pw + bgap, btn_y, cw, btn_h);
                    draw_pill_button(&canvas, hdc, &self.assets, &th, self.dpi, prc, t(self.lang, "btn_install"), ButtonStyle::Primary, hover_for(Hit::Primary, self.hover, self.hover_blend), 1.0);
                    draw_pill_button(&canvas, hdc, &self.assets, &th, self.dpi, crc, t(self.lang, "btn_cancel"), ButtonStyle::Secondary, hover_for(Hit::Secondary, self.hover, self.hover_blend), 1.0);
                    self.hits.push((prc, Hit::Primary));
                    self.hits.push((crc, Hit::Secondary));
                }
                (Page::Ready, Mode::Uninstall) => {
                    let pw = self.s(176);
                    let cw = self.s(136);
                    let bgap = self.s(12);
                    let bx = cx - (pw + cw + bgap) / 2;
                    let prc = rect_xywh(bx, btn_y, pw, btn_h);
                    let crc = rect_xywh(bx + pw + bgap, btn_y, cw, btn_h);
                    draw_pill_button(&canvas, hdc, &self.assets, &th, self.dpi, prc, t(self.lang, "btn_uninstall"), ButtonStyle::Danger, hover_for(Hit::Primary, self.hover, self.hover_blend), 1.0);
                    draw_pill_button(&canvas, hdc, &self.assets, &th, self.dpi, crc, t(self.lang, "btn_cancel"), ButtonStyle::Secondary, hover_for(Hit::Secondary, self.hover, self.hover_blend), 1.0);
                    self.hits.push((prc, Hit::Primary));
                    self.hits.push((crc, Hit::Secondary));
                }
                (Page::Done, Mode::Install) => {
                    let pw = self.s(196);
                    let cw = self.s(124);
                    let bgap = self.s(12);
                    let bx = cx - (pw + cw + bgap) / 2;
                    let prc = rect_xywh(bx, btn_y, pw, btn_h);
                    let crc = rect_xywh(bx + pw + bgap, btn_y, cw, btn_h);
                    draw_pill_button(&canvas, hdc, &self.assets, &th, self.dpi, prc, t(self.lang, "btn_launch"), ButtonStyle::Primary, hover_for(Hit::Primary, self.hover, self.hover_blend), 1.0);
                    draw_pill_button(&canvas, hdc, &self.assets, &th, self.dpi, crc, t(self.lang, "btn_close"), ButtonStyle::Secondary, hover_for(Hit::Secondary, self.hover, self.hover_blend), 1.0);
                    self.hits.push((prc, Hit::Primary));
                    self.hits.push((crc, Hit::Secondary));
                }
                (Page::Done, Mode::Uninstall) => {
                    let pw = self.s(176);
                    let prc = rect_xywh(cx - pw / 2, btn_y, pw, btn_h);
                    draw_pill_button(&canvas, hdc, &self.assets, &th, self.dpi, prc, t(self.lang, "btn_close"), ButtonStyle::Primary, hover_for(Hit::Primary, self.hover, self.hover_blend), 1.0);
                    self.hits.push((prc, Hit::Primary));
                }
                (Page::Failed(_), _) => {
                    let pw = self.s(164);
                    let cw = self.s(128);
                    let bgap = self.s(12);
                    let bx = cx - (pw + cw + bgap) / 2;
                    let prc = rect_xywh(bx, btn_y, pw, btn_h);
                    let crc = rect_xywh(bx + pw + bgap, btn_y, cw, btn_h);
                    let st = if self.mode == Mode::Uninstall { ButtonStyle::Danger } else { ButtonStyle::Primary };
                    draw_pill_button(&canvas, hdc, &self.assets, &th, self.dpi, prc, t(self.lang, "btn_retry"), st, hover_for(Hit::Primary, self.hover, self.hover_blend), 1.0);
                    draw_pill_button(&canvas, hdc, &self.assets, &th, self.dpi, crc, t(self.lang, "btn_close"), ButtonStyle::Secondary, hover_for(Hit::Secondary, self.hover, self.hover_blend), 1.0);
                    self.hits.push((prc, Hit::Primary));
                    self.hits.push((crc, Hit::Secondary));
                }
                (Page::Working, _) => {}
            }
        }

        // 6. Footer
        let footer = format!(
            "KryonWeb v{}  ·  {}  ·  AKZ Team",
            work::APP_VERSION,
            t(self.lang, "footer_per_user")
        );
        draw_text_centered(
            hdc,
            self.assets.font_badge,
            &footer,
            rect_xywh(self.s(20), h - self.s(30), w - self.s(40), self.s(20)),
            th.text_muted,
        );
    }
}

unsafe extern "system" fn setup_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let x = (lparam.0 & 0xFFFF) as i16 as i32;
    let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;

    match msg {
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(hwnd, &mut ps);
            if !hdc.is_invalid() {
                with_state(|s| s.paint(hdc));
            }
            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_TIMER => {
            if wparam.0 == TIMER_ANIM {
                with_state(|s| s.tick());
            }
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            with_state(|s| {
                if !s.tracking_mouse {
                    let mut tme = TRACKMOUSEEVENT {
                        cbSize: mem::size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    let _ = TrackMouseEvent(&mut tme);
                    s.tracking_mouse = true;
                }
                let h = s.hit_at(x, y);
                if h != s.hover {
                    s.hover = h;
                    s.hover_blend = 0.0;
                }
            });
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            with_state(|s| {
                s.tracking_mouse = false;
                s.hover = None;
                s.hover_blend = 0.0;
            });
            LRESULT(0)
        }
        WM_SETCURSOR => {
            if (lparam.0 & 0xFFFF) as u32 == HTCLIENT {
                let is_hand = with_state(|s| s.hover.is_some()).unwrap_or(false);
                if is_hand {
                    if let Ok(cur) = LoadCursorW(None, IDC_HAND) {
                        let _ = SetCursor(Some(cur));
                        return LRESULT(1);
                    }
                }
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_LBUTTONDOWN => {
            let empty = with_state(|s| s.hit_at(x, y).is_none()).unwrap_or(false);
            if empty {
                let _ = ReleaseCapture();
                SendMessageW(
                    hwnd,
                    WM_NCLBUTTONDOWN,
                    Some(WPARAM(HTCAPTION as usize)),
                    Some(LPARAM(0)),
                );
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            with_state(|s| {
                if let Some(h) = s.hit_at(x, y) {
                    s.on_click(h);
                }
            });
            LRESULT(0)
        }
        WM_KEYDOWN => {
            with_state(|s| match VIRTUAL_KEY(wparam.0 as u16) {
                VK_RETURN => {
                    if s.mode != Mode::Uninstall || s.page == Page::Done {
                        s.on_click(Hit::Primary);
                    }
                }
                VK_ESCAPE => s.on_click(Hit::Secondary),
                _ => {}
            });
            LRESULT(0)
        }
        WM_DPICHANGED => {
            let new_dpi = ((wparam.0 & 0xFFFF) as u32).max(96);
            with_state(|s| {
                if s.dpi != new_dpi {
                    s.dpi = new_dpi;
                    s.assets.rebuild_fonts(new_dpi);
                    if !s.font_head.0.is_null() {
                        let _ = DeleteObject(HGDIOBJ(s.font_head.0));
                    }
                    if !s.font_pct.0.is_null() {
                        let _ = DeleteObject(HGDIOBJ(s.font_pct.0));
                    }
                    s.font_head = create_ui_font(new_dpi, 24, FW_BOLD.0 as i32);
                    s.font_pct = create_ui_font(new_dpi, 18, FW_SEMIBOLD.0 as i32);
                }
            });
            if lparam.0 != 0 {
                let rc = *(lparam.0 as *const RECT);
                let _ = SetWindowPos(
                    hwnd,
                    None,
                    rc.left,
                    rc.top,
                    rc.right - rc.left,
                    rc.bottom - rc.top,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
            let _ = InvalidateRect(Some(hwnd), None, false);
            LRESULT(0)
        }
        WM_CLOSE => {
            let busy = with_state(|s| s.page == Page::Working).unwrap_or(false);
            if !busy {
                let _ = KillTimer(Some(hwnd), TIMER_ANIM);
                let _ = DestroyWindow(hwnd);
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn run_custom_ui(mode: Mode) -> Result<(), ()> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    let _gdiplus = GdiPlusGuard::init().ok_or(())?;
    let lang = detect_initial_lang();

    let (hwnd, dpi) = unsafe {
        let hmod = GetModuleHandleW(None).map_err(|_| ())?;
        let hinst = HINSTANCE(hmod.0);
        let class_name = w!("KryonWebSetupWindow");
        let wc = WNDCLASSEXW {
            cbSize: mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW | CS_DROPSHADOW,
            lpfnWndProc: Some(setup_wnd_proc),
            hInstance: hinst,
            hIcon: LoadIconW(Some(hinst), PCWSTR(1 as *const u16)).unwrap_or_default(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: class_name,
            ..Default::default()
        };
        if RegisterClassExW(&wc) == 0 {
            return Err(());
        }

        let dpi = GetDpiForSystem().max(96);
        let w = scale_dpi(WIN_W, dpi);
        let h = scale_dpi(WIN_H, dpi);
        let sw = GetSystemMetrics(SM_CXSCREEN);
        let sh = GetSystemMetrics(SM_CYSCREEN);
        let x = ((sw - w) / 2).max(0);
        let y = ((sh - h) / 2).max(0);

        let title = HSTRING::from(match mode {
            Mode::Install => t(lang, "install_title"),
            Mode::Uninstall => t(lang, "uninstall_title"),
        });

        let hwnd = CreateWindowExW(
            WS_EX_APPWINDOW,
            class_name,
            &title,
            WS_POPUP | WS_MINIMIZEBOX | WS_SYSMENU,
            x,
            y,
            w,
            h,
            None,
            None,
            Some(hinst),
            None,
        )
        .map_err(|_| ())?;

        let dark: i32 = 1;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &dark as *const _ as *const _,
            mem::size_of::<i32>() as u32,
        );
        let corner = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &corner as *const _ as *const _,
            mem::size_of_val(&corner) as u32,
        );

        (hwnd, dpi)
    };

    let (tx, rx) = mpsc::channel();
    let already_installed = if mode == Mode::Install {
        work::installed_version()
    } else {
        None
    };

    let state = SetupState {
        hwnd,
        dpi,
        mode,
        page: Page::Ready,
        lang,
        already_installed,
        create_desktop: true,
        create_start_menu: true,
        born: Instant::now(),
        phase_since: Instant::now(),
        goal_progress: 0.0,
        shown_progress: 0.0,
        current_step: WorkStep::PreparingFolder,
        pending_install: None,
        pending_uninstall: None,
        installed_exe: None,
        uninstall_result: None,
        tx,
        rx,
        hits: Vec::new(),
        hover: None,
        hover_blend: 0.0,
        tracking_mouse: false,
        assets: GfxAssets::new(dpi),
        font_head: create_ui_font(dpi, 24, FW_BOLD.0 as i32),
        font_pct: create_ui_font(dpi, 18, FW_SEMIBOLD.0 as i32),
    };

    SETUP.with(|cell| *cell.borrow_mut() = Some(state));

    unsafe {
        let _ = SetTimer(Some(hwnd), TIMER_ANIM, 16, None);
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }

    let deferred = SETUP.with(|cell| {
        cell.borrow_mut()
            .take()
            .and_then(|s| s.uninstall_result.clone())
            .filter(|out| out.needs_deferred_cleanup)
            .map(|out| out.install_dir)
    });

    if let Some(dir) = deferred {
        let uninstaller_path = dir.join("KryonWeb-Uninstall.exe");
        if let Err(err) = work::schedule_self_cleanup(&uninstaller_path, &dir, std::process::id()) {
            show_error(&format!(
                "KryonWeb was removed, but could not schedule removal of KryonWeb-Uninstall.exe:\n{err}"
            ));
        }
    }

    Ok(())
}

fn run_fallback_install() {
    let dir = work::install_dir();
    let msg = HSTRING::from(format!(
        "Install KryonWeb v{} to:\n{}\n\n\
         This will create Start Menu and Desktop shortcuts.",
        work::APP_VERSION,
        dir.display()
    ));
    let answer = unsafe { MessageBoxW(None, &msg, w!("KryonWeb Setup"), MB_YESNO | MB_ICONQUESTION) };
    if answer != IDYES {
        return;
    }

    let out = match work::install(true, true, |_, _| {}) {
        Ok(out) => out,
        Err(err) => {
            show_error(&err);
            return;
        }
    };

    let launch = unsafe {
        MessageBoxW(
            None,
            w!("KryonWeb has been installed successfully!\n\nLaunch KryonWeb now?"),
            w!("KryonWeb Setup"),
            MB_YESNO | MB_ICONINFORMATION,
        )
    };
    if launch == IDYES {
        work::launch_installed_app(&out.exe_path);
    }
}

fn run_fallback_uninstall() {
    let answer = unsafe {
        MessageBoxW(
            None,
            w!("Remove KryonWeb from this computer?\n\nYour browsing data folder will be kept safe unless you delete it manually."),
            w!("KryonWeb Uninstall"),
            MB_YESNO | MB_ICONQUESTION,
        )
    };
    if answer != IDYES {
        return;
    }

    let out = match work::uninstall(|_, _| {}) {
        Ok(out) => out,
        Err(err) => {
            show_error(&err);
            return;
        }
    };

    let done_msg = if out.data_preserved {
        format!(
            "KryonWeb has been uninstalled.\n\nYour browsing data folder was kept at:\n{}",
            out.data_dir.display()
        )
    } else {
        "KryonWeb has been uninstalled.".to_string()
    };
    let done_wide = HSTRING::from(done_msg);
    unsafe {
        MessageBoxW(
            None,
            &done_wide,
            w!("KryonWeb Uninstall"),
            MB_OK | MB_ICONINFORMATION,
        );
    }

    if out.needs_deferred_cleanup {
        let uninstaller_path = out.install_dir.join("KryonWeb-Uninstall.exe");
        if let Err(err) =
            work::schedule_self_cleanup(&uninstaller_path, &out.install_dir, std::process::id())
        {
            show_error(&format!(
                "KryonWeb was removed, but could not schedule removal of KryonWeb-Uninstall.exe:\n{err}"
            ));
        }
    }
}

fn show_error(msg: &str) {
    let wide = HSTRING::from(msg);
    unsafe {
        MessageBoxW(None, &wide, w!("KryonWeb Setup Error"), MB_OK | MB_ICONERROR);
    }
}

fn main() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }

    let is_uninstall = std::env::args().any(|a| {
        let l = a.to_ascii_lowercase();
        l == "--uninstall" || l == "/uninstall" || l == "-uninstall"
    });
    let mode = if is_uninstall {
        Mode::Uninstall
    } else {
        Mode::Install
    };

    if run_custom_ui(mode).is_err() {
        match mode {
            Mode::Install => run_fallback_install(),
            Mode::Uninstall => run_fallback_uninstall(),
        }
    }

    unsafe {
        CoUninitialize();
    }
}
