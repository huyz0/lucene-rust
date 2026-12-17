//! The data-pack directory entry point; the analysis modules themselves are
//! registered by [`lucene_engine::analysis_modules`].

/// `lucene_analysis::data_pack::add_pack_dir`: `path` (UTF-8) is searched
/// for data packs after the directories added before.
///
/// # Safety
/// `path` must be valid for `path_len` bytes.
#[no_mangle]
pub unsafe extern "C" fn ffi_add_data_pack_dir(path: *const u8, path_len: usize) -> i32 {
    crate::error::guard(|| {
        // SAFETY: caller contract.
        let path = unsafe { crate::raw::bytes_from_raw(path, path_len)? };
        let path = std::str::from_utf8(path).map_err(|_| crate::error::FfiStatus::InvalidUtf8)?;
        lucene_analysis::data_pack::add_pack_dir(path);
        Ok(())
    })
}

#[test]
fn pack_directory_registration_checks_utf8_and_deduplicates() {
    let register = |bytes: &[u8]| {
        // SAFETY: the input slice stays live for this call.
        unsafe { ffi_add_data_pack_dir(bytes.as_ptr(), bytes.len()) }
    };
    assert_eq!(
        register(&[0xff]),
        crate::error::FfiStatus::InvalidUtf8.code()
    );
    let tmp = lucene_util::test_support::TempDir::new("pack-dir");
    let path = tmp.path().to_str().unwrap().as_bytes();
    assert_eq!(register(path), 0);
    assert_eq!(register(path), 0);
    let dirs = lucene_analysis::data_pack::pack_dirs();
    assert_eq!(
        dirs.iter()
            .filter(|dir| dir.as_path() == tmp.path())
            .count(),
        1
    );
}
