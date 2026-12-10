//! Embute o ícone e os metadados de versão no executável do Windows.

fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico")
            .set("ProductName", "Xpad Tester")
            .set("FileDescription", "Xpad Tester - testador de controle Xbox");
        if let Err(e) = res.compile() {
            // Sem o compilador de recursos (rc.exe) o app ainda compila, só fica sem ícone no .exe.
            println!("cargo:warning=não foi possível embutir o ícone: {e}");
        }
    }
}
