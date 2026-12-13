fn main() {
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    {
        oxitone_acemusic_mlx::cli::run_from_env();
    }

    #[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
    {
        eprintln!("oxitone-acemusic-mlx requires Apple Silicon macOS (aarch64-apple-darwin).");
        std::process::exit(1);
    }
}
