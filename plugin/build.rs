use std::env;
fn main() {
    println!("cargo:rerun-if-changed=src/obs.c");
    for var in ["OBS_INCLUDE_DIR", "OBS_LIB_DIR"] {
        println!("cargo:rerun-if-env-changed={var}");
    }
    let mut cc = cc::Build::new();
    cc.file("src/obs.c").define("HAVE_OBSCONFIG_H", None);
    if let Some(dir) = env::var_os("OBS_INCLUDE_DIR") {
        cc.include(dir);
        println!(
            "cargo:rustc-link-search=native={}",
            env::var("OBS_LIB_DIR").expect("OBS_LIB_DIR required")
        );
        println!("cargo:rustc-link-lib=obs");
    } else {
        for p in pkg_config::Config::new()
            .atleast_version("32.2.2")
            .probe("libobs")
            .expect("Install libobs-dev or specify OBS_INCLUDE_DIR and OBS_LIB_DIR")
            .include_paths
        {
            cc.include(p.join("obs")).include(p);
        }
    }
    for key in ["OBS_CONFIG_DIR", "OBS_PTHREAD_DIR", "SIMDE_INCLUDE_DIR"] {
        println!("cargo:rerun-if-env-changed={key}");
        if let Some(dir) = env::var_os(key) {
            cc.include(dir);
        }
    }
    cc.flag_if_supported("/std:c17")
        .flag_if_supported("/utf-8")
        .compile("obs_adapter");
}
