fn main() {
    // Cargo rebuilds the crate when this script's output changes. Forwarding
    // the variable through rustc-env is what makes a new URL recompile the client.
    println!("cargo:rerun-if-env-changed=VISUAL_TEST_APP_SERVER_URL");
    let url = std::env::var("VISUAL_TEST_APP_SERVER_URL")
        .unwrap_or_default()
        .replace(['\r', '\n'], "");
    println!("cargo:rustc-env=VISUAL_TEST_APP_SERVER_URL={url}");
}
