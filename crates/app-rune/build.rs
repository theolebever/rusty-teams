fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    // Same rules as the GPUI app (crates/app/build.rs): only a `v*` tag build checks for updates.
    println!("cargo:rerun-if-env-changed=GITHUB_REF_NAME");
    println!("cargo:rerun-if-env-changed=GITHUB_REF_TYPE");
    if let Ok(tag) = std::env::var("GITHUB_REF_NAME")
        && std::env::var("GITHUB_REF_TYPE").as_deref() == Ok("tag")
        && tag.starts_with('v')
    {
        println!("cargo:rustc-env=TEAMS_RELEASE_TAG={tag}");
    }
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rerun-if-changed=../app/assets/icon/app.rc");
        println!("cargo:rerun-if-changed=../app/assets/icon/teams-fast.ico");
        embed_resource::compile(
            "../app/assets/icon/app.rc",
            embed_resource::ParamsIncludeDirs(&["../app/assets/icon"]),
        )
        .manifest_optional()
        .unwrap();
    }
}
