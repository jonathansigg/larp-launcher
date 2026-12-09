fn main() {
    // the Google Drive backup's OAuth client (gdrive.rs, option_env!): rebuild when it changes
    println!("cargo:rerun-if-env-changed=LARP_GOOGLE_CLIENT_ID");
    println!("cargo:rerun-if-env-changed=LARP_GOOGLE_CLIENT_SECRET");
    tauri_build::build()
}
