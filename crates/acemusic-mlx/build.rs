fn main() {
    println!("cargo:rustc-check-cfg=cfg(has_mlx_native)");
    println!("cargo:rerun-if-changed=src/shaders/dsp_stft_resample.metal");
    println!("cargo:rerun-if-changed=src/shaders/roformer_ops.metal");
    println!("cargo:rustc-link-arg=-Wl,-rpath,@executable_path");
    if let Ok(lib_dir) = std::env::var("DEP_ACEMUSIC_MLX_NATIVE_LIB_DIR") {
        if !lib_dir.is_empty() {
            println!("cargo:rustc-cfg=has_mlx_native");
            println!("cargo:rustc-link-arg=-Wl,-rpath,{lib_dir}");
        }
    }
}
