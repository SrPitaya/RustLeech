use std::path::PathBuf;
use std::rc::Rc;

use image::{ImageBuffer, Rgba};
use slint::platform::software_renderer::{
    MinimalSoftwareWindow, PremultipliedRgbaColor, RepaintBufferType,
};
use slint::{ModelRc, PhysicalSize, SharedString, VecModel};

slint::include_modules!();

struct SoftwarePlatform {
    window: Rc<MinimalSoftwareWindow>,
}

impl slint::platform::Platform for SoftwarePlatform {
    fn create_window_adapter(
        &self,
    ) -> Result<Rc<dyn slint::platform::WindowAdapter>, slint::PlatformError> {
        Ok(self.window.clone())
    }
}

fn render_to_png(window: &Rc<MinimalSoftwareWindow>, width: u32, height: u32, out_path: &PathBuf) {
    window.set_size(PhysicalSize::new(width, height));
    let mut buffer = vec![PremultipliedRgbaColor::default(); (width * height) as usize];
    window.draw_if_needed(|renderer| {
        renderer.render(&mut buffer, width as usize);
    });

    let mut img: ImageBuffer<Rgba<u8>, Vec<u8>> = ImageBuffer::new(width, height);
    for (idx, px) in buffer.iter().enumerate() {
        let x = (idx as u32) % width;
        let y = (idx as u32) / width;
        img.put_pixel(x, y, Rgba([px.red, px.green, px.blue, px.alpha]));
    }
    img.save(out_path).expect("Failed to save snapshot PNG");
    println!("Saved snapshot: {}", out_path.display());
}

fn main() {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::ReusedBuffer);
    slint::platform::set_platform(Box::new(SoftwarePlatform {
        window: window.clone(),
    }))
    .expect("Failed to set software platform");

    let ui = MainWindow::new().expect("Failed to create MainWindow");
    ui.set_total_dl_text(SharedString::from("13.4 MB/s"));
    ui.set_total_ul_text(SharedString::from("512.0 KB/s"));
    ui.set_total_peers(48);
    ui.set_count_all(3);
    ui.set_count_downloading(1);
    ui.set_count_completed(1);
    ui.set_count_paused(1);
    ui.set_download_limit_mbps(10);
    ui.set_auto_pause_on_complete(true);
    ui.set_save_folder_label(SharedString::from("Downloads"));
    ui.set_dl_sparkline_path(SharedString::from(
        "M 0 34 L 40 30 L 80 26 L 120 18 L 160 12 L 200 15 L 240 8 L 300 10",
    ));
    ui.set_torrents(ModelRc::new(VecModel::from(vec![
        TorrentItemData {
            id: SharedString::from("0"),
            name: SharedString::from("debian-13.8.0-amd64-netinst.iso"),
            state_label: SharedString::from("Downloading"),
            is_done: false,
            is_paused: false,
            progress: 0.42,
            progress_text: SharedString::from("42.0%"),
            size_text: SharedString::from("318.4 MB / 758.0 MB"),
            dl_text: SharedString::from("13.4 MB/s"),
            ul_text: SharedString::from("512.0 KB/s"),
            peers_text: SharedString::from("48 peers"),
            eta_text: SharedString::from("00:32"),
            file_count: 1,
            error_text: SharedString::from(""),
        },
        TorrentItemData {
            id: SharedString::from("1"),
            name: SharedString::from("ubuntu-pack-multifile"),
            state_label: SharedString::from("Paused"),
            is_done: false,
            is_paused: true,
            progress: 0.18,
            progress_text: SharedString::from("18.0%"),
            size_text: SharedString::from("1.0 GB / 5.8 GB"),
            dl_text: SharedString::from("0.0 B/s"),
            ul_text: SharedString::from("0.0 B/s"),
            peers_text: SharedString::from("0 peers"),
            eta_text: SharedString::from("--:--"),
            file_count: 12,
            error_text: SharedString::from(""),
        },
        TorrentItemData {
            id: SharedString::from("2"),
            name: SharedString::from("fedora-workstation.iso"),
            state_label: SharedString::from("Error"),
            is_done: false,
            is_paused: false,
            progress: 0.05,
            progress_text: SharedString::from("5.0%"),
            size_text: SharedString::from("100.0 MB / 2.0 GB"),
            dl_text: SharedString::from("0.0 B/s"),
            ul_text: SharedString::from("0.0 B/s"),
            peers_text: SharedString::from("0 peers"),
            eta_text: SharedString::from("--:--"),
            file_count: 1,
            error_text: SharedString::from("Tracker timeout: unable to connect"),
        },
    ])));
    ui.set_selected_index(0);
    ui.set_toast_visible(true);
    ui.set_toast_kind(SharedString::from("success"));
    ui.set_toast_text(SharedString::from("Added: debian-13.8.0-amd64-netinst.iso"));

    let out_dir = PathBuf::from(
        r"C:\Users\Axel Mis\.gemini\antigravity\brain\21aacc10-5746-4bbc-890b-e7943c8931aa\scratch\snapshots",
    );
    std::fs::create_dir_all(&out_dir).unwrap();

    ui.show().unwrap();
    render_to_png(&window, 920, 780, &out_dir.join("desktop_900x760.png"));
    render_to_png(&window, 560, 420, &out_dir.join("narrow_560x420.png"));

    ui.set_toast_visible(false);
    ui.set_files_modal_id(SharedString::from("1"));
    ui.set_files_modal_title(SharedString::from("ubuntu-pack-multifile"));
    ui.set_torrent_files(ModelRc::new(VecModel::from(vec![
        TorrentFileData {
            name: SharedString::from("ubuntu-24.04-desktop-amd64.iso"),
            size_text: SharedString::from("5.8 GB"),
            progress_text: SharedString::from("18.0%"),
            progress: 0.18,
            selected: true,
        },
        TorrentFileData {
            name: SharedString::from("SHA256SUMS.txt"),
            size_text: SharedString::from("1.2 KB"),
            progress_text: SharedString::from("100.0%"),
            progress: 1.0,
            selected: true,
        },
        TorrentFileData {
            name: SharedString::from("extras/readme-optional.pdf"),
            size_text: SharedString::from("4.5 MB"),
            progress_text: SharedString::from("0.0%"),
            progress: 0.0,
            selected: false,
        },
    ])));
    ui.set_files_modal_open(true);
    render_to_png(&window, 920, 780, &out_dir.join("files_modal_900x760.png"));

    ui.set_files_modal_open(false);
    ui.set_add_modal_title(SharedString::from("Sintel (Blender Foundation)"));
    ui.set_add_modal_summary(SharedString::from("2 of 3 files (129.2 MB / 141.6 MB)"));
    ui.set_add_modal_selected_count(2);
    ui.set_add_modal_total_count(3);
    ui.set_pending_files(ModelRc::new(VecModel::from(vec![
        PendingFileData {
            index: 0,
            name: SharedString::from("Sintel.2010.720p.mp4"),
            size_text: SharedString::from("129.0 MB"),
            selected: true,
        },
        PendingFileData {
            index: 1,
            name: SharedString::from("Sintel.es.srt"),
            size_text: SharedString::from("180.0 KB"),
            selected: true,
        },
        PendingFileData {
            index: 2,
            name: SharedString::from("poster-highres.png"),
            size_text: SharedString::from("12.4 MB"),
            selected: false,
        },
    ])));
    ui.set_add_modal_open(true);
    render_to_png(&window, 920, 780, &out_dir.join("add_modal_900x760.png"));
    render_to_png(&window, 560, 420, &out_dir.join("add_modal_560x420.png"));

    ui.set_add_modal_open(false);
    ui.set_confirm_delete_id(SharedString::from("0"));
    ui.set_confirm_delete_name(SharedString::from("debian-13.8.0-amd64-netinst.iso"));
    ui.set_confirm_delete_open(true);
    render_to_png(&window, 920, 780, &out_dir.join("delete_modal_900x760.png"));

    ui.set_confirm_delete_open(false);
    ui.set_count_all(0);
    ui.set_count_downloading(0);
    ui.set_count_completed(0);
    ui.set_count_paused(0);
    ui.set_total_peers(0);
    ui.set_total_dl_text(SharedString::from("0.0 B/s"));
    ui.set_total_ul_text(SharedString::from("0.0 B/s"));
    ui.set_dl_sparkline_path(SharedString::from("M 0 36 L 300 36"));
    ui.set_torrents(ModelRc::new(VecModel::from(Vec::<TorrentItemData>::new())));
    render_to_png(&window, 920, 780, &out_dir.join("empty_900x760.png"));
    render_to_png(&window, 480, 360, &out_dir.join("resize_guard_480x360.png"));
}
