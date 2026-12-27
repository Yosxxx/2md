fn main() {
    static_vcruntime::metabuild();
    // The name and version that Windows shows for the program. It is only signed when they are there.
    let mut resource = winresource::WindowsResource::new();
    resource.set("ProductName", "2md").set("FileDescription", "2md converter");
    resource.compile().expect("the name could not be added");
}
