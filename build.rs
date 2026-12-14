fn main() {
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        let mut res = winres::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set("ProductName", "ScrubRS");
        res.set("FileDescription", "ScrubRS File & Folder Shredder");
        res.set("CompanyName", "andrei0x309");
        res.set("LegalCopyright", "Copyright (c) 2026 andrei0x309");
        res.compile().unwrap();
    }
}
