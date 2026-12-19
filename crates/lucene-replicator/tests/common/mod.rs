/// Run the independent Java reader when verify-write-path supplies its classpath.
pub fn verify_replica(path: &std::path::Path, tag: &str, version: i64, primary_gen: i64) {
    let Some(cp) = std::env::var_os("LUCENE_REPLICA_CP") else {
        return;
    };
    let output = std::process::Command::new("java")
        .args(["--enable-native-access=ALL-UNNAMED", "-cp"])
        .arg(cp)
        .arg("VerifyReplica")
        .arg(path)
        .arg(tag)
        .arg(version.to_string())
        .arg(primary_gen.to_string())
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success() && stdout.trim() == format!("verified replica {tag}"),
        "{stdout}\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    print!("{stdout}");
}
