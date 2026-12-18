//! Reading a module's or a theme's `.tgz`.
#![cfg(feature = "tgz")]

use std::path::{Component, Path};

use flate2::Compression;
use flate2::write::GzEncoder;
use proptest::prelude::*;
use qordia_core::Limit;
use qordia_modules::fakes::tgz;
use qordia_modules::{tgz_files, tgz_files_within};

#[test]
fn a_tgz_holds_files_inside_its_folder() {
    let files = tgz_files(&tgz(&[(b"package/a/b.json", b"{}"), (b"package/c", b"x")])).unwrap();
    let expected = [
        ("a/b.json".to_owned(), b"{}".to_vec()),
        ("c".to_owned(), b"x".to_vec()),
    ];
    assert_eq!(files, expected);
}

#[test]
#[cfg_attr(miri, ignore = "compresses, slow under Miri; the test step runs it")]
fn a_tgz_holds_only_files_and_folders_inside_it() {
    let mut link = tar::Builder::new(GzEncoder::new(Vec::new(), Compression::fast()));
    let mut header = tar::Header::new_gnu();
    header.set_entry_type(tar::EntryType::Symlink);
    header.set_size(0);
    link.append_link(&mut header, "package/link.js", "../../evil.js")
        .unwrap();
    let link = tgz_files(&link.into_inner().unwrap().finish().unwrap()).unwrap_err();
    assert_eq!(
        link,
        "link.js is a Symlink, and a package holds only files and folders"
    );
    for path in [
        &b"package/../evil.js"[..],
        b"package/a/../../evil.js",
        b"package/C:/evil.js",
        b"package/a\\..\\evil.js",
        b"package/con.js",
        b"package/x. ",
    ] {
        let error = tgz_files(&tgz(&[(path, b"x")])).unwrap_err();
        assert!(
            error.ends_with("whose every part is a plain name"),
            "{error}"
        );
    }
    let loose = tgz_files(&tgz(&[(b"index.js", b"x")])).unwrap_err();
    assert_eq!(
        loose,
        "`index.js` is not in a folder, as a package's .tgz holds its files, as npm packs them"
    );
    assert!(tgz_files(b"not a tgz").is_err());
}

#[test]
#[cfg_attr(miri, ignore = "compresses, slow under Miri; the test step runs it")]
fn a_tgz_has_a_most_files() {
    let files = empty_files(Limit::ModuleFiles.max() + 1);
    let error = tgz_files(&files[0]).unwrap_err();
    assert_eq!(error, "it holds more than 1000 files and folders");
    assert_eq!(tgz_files(&files[1]).unwrap().len(), 1000);
}

/// A `.tgz` of `count` empty files in its folder, and one of a file fewer.
fn empty_files(count: usize) -> [Vec<u8>; 2] {
    let names: Vec<String> = (0..count).map(|n| format!("package/{n}.js")).collect();
    let files: Vec<(&[u8], &[u8])> = names.iter().map(|n| (n.as_bytes(), &b""[..])).collect();
    let fewer: Vec<(&[u8], &[u8])> = files.iter().skip(1).copied().collect();
    [tgz(&files), tgz(&fewer)]
}

#[test]
#[cfg_attr(miri, ignore = "compresses, slow under Miri; the test step runs it")]
fn the_runtimes_tgz_has_its_own_most_files() {
    let most = Limit::RuntimeFiles.max();
    let [over, within] = empty_files(most + 1);
    let read = |tgz: &[u8]| tgz_files_within(tgz, Limit::RuntimeFiles, Limit::RuntimeBytes);
    let error = format!("it holds more than {most} files and folders");
    assert_eq!(read(&over), Err(error));
    assert_eq!(read(&within).unwrap().len(), most);
    assert!(tgz_files(&within).is_err());
}

#[test]
#[cfg_attr(miri, ignore = "compresses, slow under Miri; the test step runs it")]
fn a_tgz_unpacks_to_a_most_bytes() {
    let most = Limit::ModuleBytes.max();
    let zeros = vec![0; most];
    let error = tgz_files(&tgz(&[(b"package/big.js", &zeros)]));
    assert_eq!(error, Err(format!("it unpacks to more than {most} bytes")));
}

/// The tar archive of `files`, with the two empty blocks that end it.
#[cfg(test)]
fn tar(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut archive = tar::Builder::new(Vec::new());
    for (path, data) in files {
        let mut header = tar::Header::new_gnu();
        header.set_size(u64::try_from(data.len()).unwrap());
        archive.append_data(&mut header, path, *data).unwrap();
    }
    archive.into_inner().unwrap()
}

#[cfg(test)]
fn gzip(bytes: &[u8]) -> Vec<u8> {
    let mut gz = GzEncoder::new(Vec::new(), Compression::fast());
    std::io::Write::write_all(&mut gz, bytes).unwrap();
    gz.finish().unwrap()
}

#[test]
#[cfg_attr(miri, ignore = "compresses, slow under Miri; the test step runs it")]
fn a_tgz_holds_nothing_after_its_archive_nor_one_path_twice() {
    let theme = tar(&[("package/a.json", b"{}")]);
    let hidden = tar(&[("package/b.js", b"alert(1)")]);
    let after_its_end = gzip(&[theme.clone(), hidden.clone()].concat());
    let second_member = [gzip(&theme), gzip(&hidden)].concat();
    for bytes in [after_its_end, second_member] {
        let error = tgz_files(&bytes).unwrap_err();
        assert_eq!(error, "it holds more after the end of its archive");
    }
    let padded = gzip(&[theme, vec![0; 10_240]].concat());
    assert_eq!(tgz_files(&padded).unwrap().len(), 1);
    let twice = tar(&[("package/a.json", b"{}"), ("package/A.json", b"{}")]);
    let error = tgz_files(&gzip(&twice)).unwrap_err();
    assert_eq!(error, "A.json is in it more than once");
}

proptest! {
    #[test]
    fn no_path_leads_out_of_the_tgz(raw in proptest::collection::vec(1..=255_u8, 1..64)) {
        if let Ok(files) = tgz_files(&tgz(&[(&raw, b"x")])) {
            for (path, _) in files {
                let path = Path::new(&path);
                prop_assert!(path.components().all(|c| matches!(c, Component::Normal(_))));
                prop_assert!(Path::new("root").join(path).starts_with("root"));
            }
        }
    }

    #[test]
    fn plain_paths_are_kept(parts in proptest::collection::vec("m[a-z0-9_-]{0,7}(\\.[a-z]{1,3})?", 1..5)) {
        let raw = format!("package/{}", parts.join("/"));
        let files = tgz_files(&tgz(&[(raw.as_bytes(), b"x")])).unwrap();
        prop_assert_eq!(files, vec![(parts.join("/"), b"x".to_vec())]);
    }
}
