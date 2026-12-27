fn main() {
    static_vcruntime::metabuild();
    println!("cargo:rerun-if-changed=assets/icon.ico");
    let mut resource = winresource::WindowsResource::new();
    resource.set_icon("assets/icon.ico");
    resource.set("ProductName", "2md").set("FileDescription", "2md");
    resource.compile().expect("the icon could not be added");
}
