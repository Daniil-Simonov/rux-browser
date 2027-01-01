//! Gives the EXE its icon, name and version, as Windows shows them.
fn main() {
    println!("cargo:rerun-if-changed=installer/rux.ico");
    let mut resource = winresource::WindowsResource::new();
    resource
        .set_icon("installer/rux.ico")
        .set("ProductName", "Rux Browser")
        .set("FileDescription", "Rux Browser");
    resource.compile().expect("resources of the EXE");
}
