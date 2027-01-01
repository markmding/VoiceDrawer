fn main() {
    tauri_build::build();

    // Tauri 用 Cargo feature `custom-protocol` 判断「生产环境还是开发环境」。
    //
    // 未启用时 `generate_context!` 认为处于开发模式，**不把前端资源嵌进二进制**，
    // 转而去找 `build.devUrl`（http://localhost:1420）—— 于是这个 exe 独立运行
    // 时会报「找不到页面」。`tauri build` 会自动带上该 feature，
    // `cargo build --release` 不会。
    //
    // 这里发一条警告，让误用 `cargo build` 的人立刻知道问题出在哪。
    if std::env::var("CARGO_FEATURE_CUSTOM_PROTOCOL").is_err() {
        println!(
            "cargo:warning=未启用 custom-protocol feature —— 这是**开发模式**构建，\
             前端资源未嵌入二进制，独立运行会报「找不到页面」。\
             发行版请用：cargo build --release --features custom-protocol \
             （或 pnpm tauri:build）"
        );
    }
}
