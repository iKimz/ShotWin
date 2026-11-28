fn main() {
    println!("cargo:rerun-if-changed=packaging/Assets/Shotwin.ico");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut resources = winres::WindowsResource::new();
        resources
            .set_icon("packaging/Assets/Shotwin.ico")
            .set("FileDescription", "Shotwin screenshot editor")
            .set("ProductName", "Shotwin")
            .set("CompanyName", "iKimz");
        resources
            .compile()
            .expect("Windows icon resources must compile successfully");
    }
}
