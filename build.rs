fn main() {
    slint_build::compile("ui/app.slint").expect("Failed to compile Slint UI");

    #[cfg(target_os = "windows")]
    {
        let mut res = winres::WindowsResource::new();
        res.set_icon("assets/rustleech.ico");
        res.set("ProductName", "RustLeech");
        res.set("FileDescription", "RustLeech - Mini Torrent Downloader");
        res.set("InternalName", "RustLeech");
        res.compile().expect("Failed to embed Windows resources");
    }
}
