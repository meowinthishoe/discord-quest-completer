fn main() {
    println!("cargo:rerun-if-changed=src/main.cpp");

    if std::env::var("CARGO_CFG_TARGET_OS").unwrap() != "windows" {
        return;
    }

    let mut build = cc::Build::new();
    build.cpp(true).file("src/main.cpp");

    // Both toolchains leave out the C runtime to keep the executable small
    if std::env::var("CARGO_CFG_TARGET_ENV").unwrap() == "gnu" {
        build
            .cpp_link_stdlib(None)
            .warnings(false)
            .opt_level_str("s")
            .flag("-fno-builtin")
            .flag("-fno-exceptions")
            .flag("-fno-rtti")
            .flag("-fno-stack-protector")
            .flag("-fno-asynchronous-unwind-tables")
            // Keeps the loop inside memset from being turned into a call to memset
            .flag("-fno-tree-loop-distribute-patterns")
            .compile("runner_cpp");

        println!("cargo:rustc-link-arg=-nostartfiles");
        println!("cargo:rustc-link-arg=-Wl,--entry=mainEntryPoint");
        println!("cargo:rustc-link-arg=-Wl,--subsystem,windows");
    } else {
        build.flag("/GS-").flag("/O1").compile("runner_cpp");

        println!("cargo:rustc-link-arg=/NODEFAULTLIB");
        println!("cargo:rustc-link-arg=/ENTRY:mainEntryPoint");
        println!("cargo:rustc-link-arg=/SUBSYSTEM:WINDOWS");
        println!("cargo:rustc-link-arg=/ALIGN:16");
        println!("cargo:rustc-link-arg=/FILEALIGN:16");
    }

    println!("cargo:rustc-link-lib=kernel32");
    println!("cargo:rustc-link-lib=user32");
    println!("cargo:rustc-link-lib=shell32");
    println!("cargo:rustc-link-lib=gdi32");
}
