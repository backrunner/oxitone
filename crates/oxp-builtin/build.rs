fn main() {
    println!("cargo:rerun-if-env-changed=OXITONE_OXP_PLUGIN_ID");
    let selected =
        std::env::var("OXITONE_OXP_PLUGIN_ID").unwrap_or_else(|_| "oxitone.eq".to_string());
    println!("cargo:rustc-env=OXITONE_SELECTED_PLUGIN_ID={selected}");
}
