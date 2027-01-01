#![expect(clippy::print_stderr)]

#[expect(clippy::allow_attributes)]
#[allow(dead_code, unused_imports)]
mod _harness;

use _harness::go::go_available;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::OnceLock;

/// `lisette.test/root` imports `lisette.test/mid/used`. The sibling package
/// `lisette.test/mid/unused` imports `lisette.test/unreached`, which no
/// import of the root reaches.
const MODULES: &[(&str, &[(&str, &str)])] = &[
    (
        "lisette.test/root",
        &[
            (
                "go.mod",
                "module lisette.test/root\n\ngo 1.21\n\nrequire lisette.test/mid v1.0.0\n",
            ),
            (
                "root.go",
                "package root\n\nimport \"lisette.test/mid/used\"\n\nfunc Origin() used.Point { return used.Point{X: 7} }\n",
            ),
        ],
    ),
    (
        "lisette.test/mid",
        &[
            (
                "go.mod",
                "module lisette.test/mid\n\ngo 1.21\n\nrequire lisette.test/unreached v1.0.0\n",
            ),
            (
                "used/used.go",
                "package used\n\ntype Point struct{ X int }\n",
            ),
            (
                "unused/unused.go",
                "package unused\n\nimport \"lisette.test/unreached\"\n\nfunc Make() unreached.Value { return unreached.Value{N: 3} }\n",
            ),
        ],
    ),
    (
        "lisette.test/unreached",
        &[
            ("go.mod", "module lisette.test/unreached\n\ngo 1.21\n"),
            (
                "unreached.go",
                "package unreached\n\ntype Value struct{ N int }\n",
            ),
        ],
    ),
    (
        "lisette.test/platform",
        &[
            (
                "go.mod",
                "module lisette.test/platform\n\ngo 1.21\n\nrequire (\n\tlisette.test/windowsonly v1.0.0\n\tlisette.test/tagonly v1.0.0\n\tlisette.test/subpackageonly v1.0.0\n)\n",
            ),
            (
                "platform.go",
                "package platform\n\nfunc Hello() string { return \"hi\" }\n",
            ),
            (
                "platform_windows.go",
                "package platform\n\nimport \"lisette.test/windowsonly\"\n\nfunc Handle() windowsonly.Value { return windowsonly.Value{} }\n",
            ),
            (
                "platform_purego.go",
                "//go:build purego\n\npackage platform\n\nimport \"lisette.test/tagonly\"\n\nfunc Pure() tagonly.Value { return tagonly.Value{} }\n",
            ),
            (
                "generate.go",
                "//go:build ignore\n\npackage main\n\nimport _ \"lisette.test/ignored\"\n\nfunc main() {}\n",
            ),
            (
                "win/win_windows.go",
                "package win\n\nimport \"lisette.test/subpackageonly\"\n\nfunc Make() subpackageonly.Value { return subpackageonly.Value{} }\n",
            ),
        ],
    ),
    (
        "lisette.test/windowsonly",
        &[
            ("go.mod", "module lisette.test/windowsonly\n\ngo 1.21\n"),
            (
                "windowsonly.go",
                "package windowsonly\n\ntype Value struct{ N int }\n",
            ),
        ],
    ),
    (
        "lisette.test/tagonly",
        &[
            ("go.mod", "module lisette.test/tagonly\n\ngo 1.21\n"),
            (
                "tagonly.go",
                "package tagonly\n\ntype Value struct{ N int }\n",
            ),
        ],
    ),
    (
        "lisette.test/subpackageonly",
        &[
            ("go.mod", "module lisette.test/subpackageonly\n\ngo 1.21\n"),
            (
                "subpackageonly.go",
                "package subpackageonly\n\ntype Value struct{ N int }\n",
            ),
        ],
    ),
    (
        "lisette.test/diamond",
        &[
            (
                "go.mod",
                "module lisette.test/diamond\n\ngo 1.21\n\nrequire (\n\tlisette.test/left v1.0.0\n\tlisette.test/right v1.0.0\n)\n",
            ),
            (
                "diamond.go",
                "package diamond\n\nimport \"lisette.test/left\"\n\nfunc Hello() string { return left.Name() }\n",
            ),
            (
                "diamond_windows.go",
                "package diamond\n\nimport \"lisette.test/right\"\n\nfunc Other() string { return right.Name() }\n",
            ),
        ],
    ),
    (
        "lisette.test/left",
        &[
            (
                "go.mod",
                "module lisette.test/left\n\ngo 1.21\n\nrequire lisette.test/leaf v1.0.0\n",
            ),
            (
                "left.go",
                "package left\n\nimport \"lisette.test/leaf\"\n\nfunc Name() string { return leaf.Name() }\n",
            ),
        ],
    ),
    (
        "lisette.test/right",
        &[
            (
                "go.mod",
                "module lisette.test/right\n\ngo 1.21\n\nrequire lisette.test/leaf v1.0.0\n",
            ),
            (
                "right.go",
                "package right\n\nimport \"lisette.test/leaf\"\n\nfunc Name() string { return leaf.Name() }\n",
            ),
        ],
    ),
    (
        "lisette.test/leaf",
        &[
            ("go.mod", "module lisette.test/leaf\n\ngo 1.21\n"),
            (
                "leaf.go",
                "package leaf\n\nfunc Name() string { return \"leaf\" }\n",
            ),
        ],
    ),
    (
        "lisette.test/drift",
        &[
            (
                "go.mod",
                "module lisette.test/drift\n\ngo 1.21\n\nrequire (\n\tlisette.test/shared v1.0.0\n\tlisette.test/tagged v1.0.0\n)\n",
            ),
            (
                "drift.go",
                "package drift\n\nimport \"lisette.test/shared\"\n\nfunc Hello() string { return shared.Name() }\n",
            ),
            (
                "drift_purego.go",
                "//go:build purego\n\npackage drift\n\nimport \"lisette.test/tagged\"\n\nfunc Tagged() string { return tagged.Name() }\n",
            ),
        ],
    ),
    (
        "lisette.test/tagged",
        &[
            (
                "go.mod",
                "module lisette.test/tagged\n\ngo 1.21\n\nrequire lisette.test/shared v1.1.0\n",
            ),
            (
                "tagged.go",
                "package tagged\n\nimport \"lisette.test/shared\"\n\nfunc Name() string { return shared.Name() }\n",
            ),
        ],
    ),
    (
        "lisette.test/shared",
        &[
            ("go.mod", "module lisette.test/shared\n\ngo 1.21\n"),
            (
                "shared.go",
                "package shared\n\nfunc Name() string { return \"shared\" }\n",
            ),
        ],
    ),
    (
        "lisette.test/child",
        &[
            ("go.mod", "module lisette.test/child\n\ngo 1.21\n"),
            (
                "child.go",
                "package child\n\nfunc Name() string { return \"child\" }\n",
            ),
        ],
    ),
    (
        "lisette.test/taggedbroken",
        &[
            (
                "go.mod",
                "module lisette.test/taggedbroken\n\ngo 1.21\n\nrequire lisette.test/broken v1.0.0\n",
            ),
            (
                "taggedbroken.go",
                "package taggedbroken\n\nfunc Hello() string { return \"hi\" }\n",
            ),
            (
                "taggedbroken_purego.go",
                "//go:build purego\n\npackage taggedbroken\n\nimport _ \"lisette.test/broken\"\n",
            ),
        ],
    ),
    (
        "lisette.test/broken",
        &[
            ("go.mod", "module lisette.test/broken\n\ngo 1.21\n"),
            ("broken.go", "package broken\n\nimport \"unterminated\n"),
        ],
    ),
    (
        "lisette.test/taggedstdtypo",
        &[
            (
                "go.mod",
                "module lisette.test/taggedstdtypo\n\ngo 1.21\n\nrequire lisette.test/stdtypo v1.0.0\n",
            ),
            (
                "taggedstdtypo.go",
                "package taggedstdtypo\n\nfunc Hello() string { return \"hi\" }\n",
            ),
            (
                "taggedstdtypo_purego.go",
                "//go:build purego\n\npackage taggedstdtypo\n\nimport _ \"lisette.test/stdtypo\"\n",
            ),
        ],
    ),
    (
        "lisette.test/stdtypo",
        &[
            ("go.mod", "module lisette.test/stdtypo\n\ngo 1.21\n"),
            (
                "stdtypo.go",
                "package stdtypo\n\nimport _ \"encoding/doesnotexist\"\n",
            ),
        ],
    ),
    (
        "lisette.test/windowsstdtypo",
        &[
            ("go.mod", "module lisette.test/windowsstdtypo\n\ngo 1.21\n"),
            (
                "windowsstdtypo.go",
                "package windowsstdtypo\n\nfunc Hello() string { return \"hi\" }\n",
            ),
            (
                "windowsstdtypo_windows.go",
                "package windowsstdtypo\n\nimport _ \"encoding/doesnotexist\"\n",
            ),
        ],
    ),
    (
        "lisette.test/buildtag",
        &[
            ("go.mod", "module lisette.test/buildtag\n\ngo 1.21\n"),
            (
                "buildtag.go",
                "package buildtag\n\ntype Outer struct{ Inner }\n\nfunc Make() Outer { return Outer{} }\n",
            ),
            (
                "inner_default.go",
                "//go:build !special\n\npackage buildtag\n\ntype Inner struct{ Normal int }\n",
            ),
            (
                "inner_special.go",
                "//go:build special\n\npackage buildtag\n\ntype Inner struct{ Special int }\n",
            ),
        ],
    ),
    (
        "lisette.test/nest",
        &[
            ("go.mod", "module lisette.test/nest\n\ngo 1.21\n"),
            ("nest.go", "package nest\n\ntype Value struct{ N int }\n"),
        ],
    ),
    (
        "lisette.test/nest/inner",
        &[
            ("go.mod", "module lisette.test/nest/inner\n\ngo 1.21\n"),
            ("inner.go", "package inner\n\ntype Value struct{ N int }\n"),
        ],
    ),
    (
        "lisette.test/split",
        &[
            ("go.mod", "module lisette.test/split\n\ngo 1.21\n"),
            ("split.go", "package split\n\ntype Value struct{ N int }\n"),
            (
                "inner/extra/extra.go",
                "package extra\n\ntype Value struct{ N int }\n",
            ),
        ],
    ),
    (
        "lisette.test/split/inner",
        &[
            ("go.mod", "module lisette.test/split/inner\n\ngo 1.21\n"),
            ("inner.go", "package inner\n\ntype Value struct{ N int }\n"),
        ],
    ),
    (
        "lisette.test/retry",
        &[
            ("go.mod", "module lisette.test/retry\n\ngo 1.21\n"),
            ("retry.go", "package retry\n\ntype Value struct{ N int }\n"),
        ],
    ),
    (
        "lisette.test/retryfork",
        &[
            ("go.mod", "module lisette.test/retry\n\ngo 1.21\n"),
            ("retry.go", "package retry\n\ntype Value struct{ N int }\n"),
            (
                "inner/extra/extra.go",
                "package extra\n\ntype Value struct{ N int }\n",
            ),
        ],
    ),
    (
        "lisette.test/retry/inner",
        &[
            ("go.mod", "module lisette.test/retry/inner\n\ngo 1.21\n"),
            ("inner.go", "package inner\n\ntype Value struct{ N int }\n"),
            (
                "extra/extra.go",
                "package extra\n\ntype Value struct{ N int }\n",
            ),
        ],
    ),
    (
        "lisette.test/newchild",
        &[
            (
                "go.mod",
                "module lisette.test/newchild\n\ngo 1.21\n\nrequire lisette.test/newchild/inner v1.0.0\n",
            ),
            (
                "newchild.go",
                "package newchild\n\ntype Value struct{ N int }\n",
            ),
            (
                "inner/extra/extra.go",
                "package extra\n\nimport \"lisette.test/newchild/inner\"\n\ntype Value struct{ N inner.Value }\n",
            ),
        ],
    ),
    (
        "lisette.test/newchild/inner",
        &[
            ("go.mod", "module lisette.test/newchild/inner\n\ngo 1.21\n"),
            ("inner.go", "package inner\n\ntype Value struct{ N int }\n"),
        ],
    ),
    (
        "lisette.test/forked",
        &[
            ("go.mod", "module lisette.test/forked\n\ngo 1.21\n"),
            (
                "forked.go",
                "package forked\n\ntype Value struct{ N int }\n",
            ),
        ],
    ),
    (
        "lisette.test/forkedfork",
        &[
            ("go.mod", "module lisette.test/forked\n\ngo 1.21\n"),
            (
                "forked.go",
                "package forked\n\ntype Value struct{ N int }\n\nfunc ForkOnly() int { return 1 }\n",
            ),
        ],
    ),
    (
        "lisette.test/forked/inner",
        &[
            (
                "go.mod",
                "module lisette.test/forked/inner\n\ngo 1.21\n\nrequire lisette.test/forked v1.0.0\n",
            ),
            (
                "inner.go",
                "package inner\n\nimport \"lisette.test/forked\"\n\nfunc Value() int { return forked.ForkOnly() }\n",
            ),
        ],
    ),
    (
        "lisette.test/nozip",
        &[
            ("go.mod", "module lisette.test/nozip\n\ngo 1.21\n"),
            ("nozip.go", "package nozip\n\ntype Value struct{ N int }\n"),
        ],
    ),
    (
        "lisette.test/nozipfork",
        &[
            ("go.mod", "module lisette.test/nozip\n\ngo 1.21\n"),
            ("nozip.go", "package nozip\n\ntype Value struct{ N int }\n"),
        ],
    ),
    (
        "lisette.test/wide",
        &[
            ("go.mod", "module lisette.test/wide\n\ngo 1.21\n"),
            ("wide.go", "package wide\n\ntype Value struct{ N int }\n"),
            (
                "more/more.go",
                "package more\n\ntype Value struct{ N int }\n",
            ),
        ],
    ),
    (
        "lisette.test/narrowfork",
        &[
            ("go.mod", "module lisette.test/wide\n\ngo 1.21\n"),
            ("wide.go", "package wide\n\ntype Value struct{ N int }\n"),
        ],
    ),
    (
        "lisette.test/lone",
        &[
            ("go.mod", "module lisette.test/lone\n\ngo 1.21\n"),
            ("lone.go", "package lone\n\ntype Value struct{ N int }\n"),
        ],
    ),
    (
        "lisette.test/lonefork",
        &[
            ("go.mod", "module lisette.test/lone\n\ngo 1.21\n"),
            ("lone.go", "package lone\n\ntype Value struct{ N int }\n"),
            (
                "forkonly/forkonly.go",
                "package forkonly\n\ntype Value struct{ N int }\n",
            ),
        ],
    ),
    (
        "lisette.test/looproot",
        &[
            (
                "go.mod",
                "module lisette.test/looproot\n\ngo 1.21\n\nrequire (\n\tlisette.test/looptransitive v1.0.0\n\tlisette.test/loopshared v1.0.0\n\tlisette.test/loopunused v1.1.0\n)\n",
            ),
            (
                "looproot.go",
                "package looproot\n\nimport (\n\t_ \"lisette.test/loopshared\"\n\t_ \"lisette.test/looptransitive\"\n)\n",
            ),
        ],
    ),
    (
        "lisette.test/looptransitive",
        &[
            (
                "go.mod",
                "module lisette.test/looptransitive\n\ngo 1.21\n\nrequire lisette.test/loopshared v1.1.0\n",
            ),
            ("looptransitive.go", "package looptransitive\n"),
            (
                "other/other.go",
                "package other\n\nimport _ \"lisette.test/loopshared\"\n",
            ),
        ],
    ),
    (
        "lisette.test/loopshared",
        &[
            ("go.mod", "module lisette.test/loopshared\n\ngo 1.21\n"),
            ("loopshared.go", "package loopshared\n"),
        ],
    ),
    (
        "lisette.test/loopunused",
        &[
            ("go.mod", "module lisette.test/loopunused\n\ngo 1.21\n"),
            ("loopunused.go", "package loopunused\n"),
        ],
    ),
    (
        "lisette.test/hidden",
        &[
            ("go.mod", "module lisette.test/hidden\n\ngo 1.21\n"),
            (
                "hidden.go",
                "package hidden\n\ntype Value struct{ N int }\n",
            ),
            (
                "internal/secret/secret.go",
                "package secret\n\ntype Value struct{ N int }\n",
            ),
        ],
    ),
    (
        "lisette.test/grows",
        &[
            ("go.mod", "module lisette.test/grows\n\ngo 1.21\n"),
            (
                "grows.go",
                "package grows\n\nfunc Name() string { return \"grows\" }\n",
            ),
        ],
    ),
    (
        "lisette.test/needsnewer",
        &[
            (
                "go.mod",
                "module lisette.test/needsnewer\n\ngo 1.21\n\nrequire lisette.test/grows v1.1.0\n",
            ),
            (
                "needsnewer.go",
                "package needsnewer\n\nimport \"lisette.test/grows\"\n\nfunc Name() string { return grows.Name() }\n",
            ),
        ],
    ),
];

/// `lisette.test/shared` v1.1.0 imports `lisette.test/child`, which v1.0.0 does not.
const SHARED_UPGRADE: (&str, &str, &[(&str, &str)]) = (
    "lisette.test/shared",
    "v1.1.0",
    &[
        (
            "go.mod",
            "module lisette.test/shared\n\ngo 1.21\n\nrequire lisette.test/child v1.0.0\n",
        ),
        (
            "shared.go",
            "package shared\n\nimport \"lisette.test/child\"\n\nfunc Name() string { return child.Name() }\n",
        ),
    ],
);

const LEAF_UPGRADE: (&str, &str, &[(&str, &str)]) = (
    "lisette.test/leaf",
    "v1.1.0",
    &[
        ("go.mod", "module lisette.test/leaf\n\ngo 1.21\n"),
        (
            "leaf.go",
            "package leaf\n\nfunc Name() string { return \"leaf\" }\n",
        ),
    ],
);

const VERSION: &str = "v1.0.0";

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf()
}

fn go_and_bindgen_available() -> bool {
    go_available() && repo().join("bindgen/bin/bindgen").exists()
}

fn go_env() -> &'static (PathBuf, PathBuf, PathBuf) {
    static ENV: OnceLock<(PathBuf, PathBuf, PathBuf)> = OnceLock::new();
    ENV.get_or_init(|| {
        let base = Path::new(env!("CARGO_TARGET_TMPDIR")).join("cli_go_dependencies");
        let proxy = base.join("proxy");
        let modcache = base.join("modcache");
        let go_env_file = base.join("go.env");

        // The module cache keeps bindgen between runs, but not old fixture content.
        for stale in [
            modcache.join("lisette.test"),
            modcache.join("cache/download/lisette.test"),
        ] {
            make_writable(&stale);
            let _ = fs::remove_dir_all(&stale);
        }
        let _ = fs::remove_dir_all(&proxy);

        for (module, files) in MODULES {
            write_proxy_module(&proxy, module, VERSION, files);
        }
        for (module, version, files) in [
            SHARED_UPGRADE,
            LEAF_UPGRADE,
            GROWS_UPGRADE,
            NEEDSNEWER_OLDER,
            LOOP_SHARED_UPGRADE,
            LOOP_UNUSED_UPGRADE,
        ] {
            write_proxy_module(&proxy, module, version, files);
        }
        fs::remove_file(
            proxy
                .join("lisette.test/nozip/@v")
                .join(format!("{VERSION}.zip")),
        )
        .expect("failed to remove the nozip archive");
        fs::write(&go_env_file, "GOFLAGS=-modcacherw\n").expect("failed to write go.env");
        (proxy, modcache, go_env_file)
    })
}

fn make_writable(path: &Path) {
    let Ok(metadata) = fs::symlink_metadata(path) else {
        return;
    };
    let mut permissions = metadata.permissions();
    #[expect(clippy::permissions_set_readonly_false)]
    permissions.set_readonly(false);
    let _ = fs::set_permissions(path, permissions);
    if metadata.is_dir()
        && let Ok(entries) = fs::read_dir(path)
    {
        for entry in entries.flatten() {
            make_writable(&entry.path());
        }
    }
}

fn write_proxy_module(proxy: &Path, module: &str, version: &str, files: &[(&str, &str)]) {
    let dir = proxy.join(module).join("@v");
    fs::create_dir_all(&dir).unwrap();
    let list = fs::read_to_string(dir.join("list")).unwrap_or_default();
    fs::write(dir.join("list"), format!("{list}{version}\n")).unwrap();
    fs::write(
        dir.join(format!("{version}.info")),
        format!("{{\"Version\":\"{version}\",\"Time\":\"2026-01-01T00:00:00Z\"}}"),
    )
    .unwrap();
    let go_mod = files.iter().find(|(name, _)| *name == "go.mod").unwrap().1;
    fs::write(dir.join(format!("{version}.mod")), go_mod).unwrap();

    let entries: Vec<(String, &[u8])> = files
        .iter()
        .map(|(name, content)| (format!("{module}@{version}/{name}"), content.as_bytes()))
        .collect();
    fs::write(dir.join(format!("{version}.zip")), stored_zip(&entries)).unwrap();
}

fn stored_zip(entries: &[(String, &[u8])]) -> Vec<u8> {
    const DOS_DATE_1980_01_01: u16 = 0x21;
    let mut out = Vec::new();
    let mut central = Vec::new();

    for (name, data) in entries {
        let offset = out.len() as u32;
        let crc = crc32(data);
        let size = data.len() as u32;
        let name_len = name.len() as u16;

        out.extend_from_slice(&0x04034b50u32.to_le_bytes());
        for field in [20u16, 0, 0, 0, DOS_DATE_1980_01_01] {
            out.extend_from_slice(&field.to_le_bytes());
        }
        for field in [crc, size, size] {
            out.extend_from_slice(&field.to_le_bytes());
        }
        out.extend_from_slice(&name_len.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(data);

        central.extend_from_slice(&0x02014b50u32.to_le_bytes());
        for field in [20u16, 20, 0, 0, 0, DOS_DATE_1980_01_01] {
            central.extend_from_slice(&field.to_le_bytes());
        }
        for field in [crc, size, size] {
            central.extend_from_slice(&field.to_le_bytes());
        }
        for field in [name_len, 0, 0, 0, 0] {
            central.extend_from_slice(&field.to_le_bytes());
        }
        central.extend_from_slice(&0u32.to_le_bytes());
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name.as_bytes());
    }

    let central_offset = out.len() as u32;
    let central_size = central.len() as u32;
    let count = entries.len() as u16;
    out.extend_from_slice(&central);
    out.extend_from_slice(&0x06054b50u32.to_le_bytes());
    for field in [0u16, 0, count, count] {
        out.extend_from_slice(&field.to_le_bytes());
    }
    out.extend_from_slice(&central_size.to_le_bytes());
    out.extend_from_slice(&central_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = !0u32;
    for byte in data {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

fn lis(project: &Path, args: &[&str]) -> Output {
    lis_with_env(project, args, &[])
}

fn lis_with_env(project: &Path, args: &[&str], envs: &[(&str, &str)]) -> Output {
    let (proxy, modcache, go_env_file) = go_env();
    let manifest = repo().join("Cargo.toml");
    let output = Command::new("cargo")
        .args(["run", "--quiet", "--manifest-path"])
        .arg(&manifest)
        .args(["-p", "lisette", "--"])
        .args(args)
        .envs(envs.iter().copied())
        .current_dir(project)
        .env("NO_COLOR", "1")
        .env("GOPROXY", format!("file://{}", proxy.display()))
        .env("GONOSUMDB", "lisette.test")
        .env("GOPRIVATE", "")
        .env("GOMODCACHE", modcache)
        .env("GOENV", go_env_file)
        .output()
        .expect("failed to invoke lisette");
    make_writable(&modcache.join("lisette.test"));
    output
}

fn combined(output: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

const MAIN: &str = "import \"go:fmt\"\nimport \"go:lisette.test/root\"\n\nfn main() {\n  fmt.Println(root.Origin().X)\n}\n";

fn scaffold(go_dependencies: &str, main: &str) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let project = dir.path().join("app");
    fs::create_dir_all(project.join("src")).unwrap();
    fs::write(
        project.join("lisette.toml"),
        format!("[project]\nname = \"app\"\nversion = \"0.1.0\"\n{go_dependencies}"),
    )
    .unwrap();
    fs::write(project.join("src/main.lis"), main).unwrap();
    (dir, project)
}

const ROOT_ONLY: &str = "\n[dependencies.go]\n\"lisette.test/root\" = \"v1.0.0\"\n";

const RECONCILED_DEPENDENCIES: &str = "[dependencies.go]
\"lisette.test/root\" = \"v1.0.0\"
\"lisette.test/mid\" = { version = \"v1.0.0\", via = [\"lisette.test/root\"] }
";

fn go_dependencies(project: &Path) -> String {
    let manifest = fs::read_to_string(project.join("lisette.toml")).unwrap();
    let start = manifest
        .find("[dependencies.go]")
        .expect("no Go dependencies");
    manifest[start..].to_string()
}

#[test]
fn add_writes_only_modules_that_imports_reach() {
    if !go_and_bindgen_available() {
        return;
    }
    let (_dir, project) = scaffold("", MAIN);

    let added = lis(&project, &["add", "lisette.test/root"]);
    assert!(added.status.success(), "{}", combined(&added));
    assert_eq!(go_dependencies(&project), RECONCILED_DEPENDENCIES);

    let run = lis(&project, &["run"]);
    assert!(run.status.success(), "{}", combined(&run));
    assert_eq!(String::from_utf8_lossy(&run.stdout), "7\n");
}

#[test]
fn sync_adds_missing_transitive_entries() {
    if !go_and_bindgen_available() {
        return;
    }
    let (_dir, project) = scaffold(ROOT_ONLY, MAIN);

    let synced = lis(&project, &["sync"]);
    let output = combined(&synced);
    assert!(synced.status.success(), "{output}");
    assert!(output.contains("+ Added lisette.test/mid"), "{output}");
    assert_eq!(go_dependencies(&project), RECONCILED_DEPENDENCIES);

    let again = lis(&project, &["sync"]);
    assert!(
        combined(&again).contains("Manifest already in sync"),
        "{}",
        combined(&again)
    );

    let run = lis(&project, &["run"]);
    assert!(run.status.success(), "{}", combined(&run));
    assert_eq!(String::from_utf8_lossy(&run.stdout), "7\n");
}

#[test]
fn sync_adds_entries_when_source_also_imports_a_typedef_import() {
    if !go_and_bindgen_available() {
        return;
    }
    let main = "import \"go:fmt\"\nimport \"go:lisette.test/root\"\nimport \"go:lisette.test/mid/used\"\n\nfn main() {\n  let p: used.Point = root.Origin()\n  fmt.Println(p.X)\n}\n";
    let (_dir, project) = scaffold(ROOT_ONLY, main);

    let synced = lis(&project, &["sync"]);
    assert!(synced.status.success(), "{}", combined(&synced));
    assert_eq!(go_dependencies(&project), RECONCILED_DEPENDENCIES);

    let run = lis(&project, &["run"]);
    assert!(run.status.success(), "{}", combined(&run));
    assert_eq!(String::from_utf8_lossy(&run.stdout), "7\n");
}

#[test]
fn sync_adds_modules_that_a_transitive_subpackage_import_reaches() {
    if !go_and_bindgen_available() {
        return;
    }
    let main = "import \"go:fmt\"\nimport \"go:lisette.test/root\"\nimport \"go:lisette.test/mid/unused\"\n\nfn main() {\n  fmt.Println(root.Origin().X + unused.Make().N)\n}\n";
    let (_dir, project) = scaffold("", main);

    let added = lis(&project, &["add", "lisette.test/root"]);
    assert!(added.status.success(), "{}", combined(&added));
    assert_eq!(go_dependencies(&project), RECONCILED_DEPENDENCIES);

    let synced = lis(&project, &["sync"]);
    let output = combined(&synced);
    assert!(synced.status.success(), "{output}");
    assert!(
        output.contains("+ Added lisette.test/unreached"),
        "{output}"
    );
    assert_eq!(
        go_dependencies(&project),
        format!(
            "{RECONCILED_DEPENDENCIES}\"lisette.test/unreached\" = {{ version = \"v1.0.0\", via = [\"lisette.test/mid\"] }}\n"
        )
    );

    let run = lis(&project, &["run"]);
    assert!(run.status.success(), "{}", combined(&run));
    assert_eq!(String::from_utf8_lossy(&run.stdout), "10\n");
}

#[test]
fn sync_repeats_until_newly_declared_imports_resolve() {
    if !go_and_bindgen_available() {
        return;
    }
    let main = "import \"go:fmt\"\nimport \"go:lisette.test/root\"\nimport \"go:lisette.test/mid/unused\"\n\nfn main() {\n  fmt.Println(root.Origin().X + unused.Make().N)\n}\n";
    let (_dir, project) = scaffold(ROOT_ONLY, main);

    let synced = lis(&project, &["sync"]);
    assert!(synced.status.success(), "{}", combined(&synced));
    assert_eq!(
        go_dependencies(&project),
        format!(
            "{RECONCILED_DEPENDENCIES}\"lisette.test/unreached\" = {{ version = \"v1.0.0\", via = [\"lisette.test/mid\"] }}\n"
        )
    );

    let run = lis(&project, &["run"]);
    assert!(run.status.success(), "{}", combined(&run));
    assert_eq!(String::from_utf8_lossy(&run.stdout), "10\n");
}

const PLATFORM_MAIN: &str = "import \"go:fmt\"\nimport \"go:lisette.test/platform\"\n\nfn main() {\n  fmt.Println(platform.Hello())\n}\n";

#[test]
fn add_declares_modules_that_other_targets_and_tags_import() {
    if !go_and_bindgen_available() {
        return;
    }
    let (_dir, project) = scaffold("", PLATFORM_MAIN);

    let added = lis(&project, &["add", "lisette.test/platform"]);
    let output = combined(&added);
    assert!(added.status.success(), "{output}");
    assert!(!output.contains("lisette.test/ignored"), "{output}");
    assert_eq!(
        go_dependencies(&project),
        "[dependencies.go]
\"lisette.test/platform\" = \"v1.0.0\"
\"lisette.test/subpackageonly\" = { version = \"v1.0.0\", via = [\"lisette.test/platform\"] }
\"lisette.test/tagonly\" = { version = \"v1.0.0\", via = [\"lisette.test/platform\"] }
\"lisette.test/windowsonly\" = { version = \"v1.0.0\", via = [\"lisette.test/platform\"] }
"
    );

    let windows = lis(&project, &["check", "--target", "windows/amd64"]);
    assert!(windows.status.success(), "{}", combined(&windows));

    let run = lis(&project, &["run"]);
    assert!(run.status.success(), "{}", combined(&run));
    assert_eq!(String::from_utf8_lossy(&run.stdout), "hi\n");
}

#[test]
fn sync_declares_modules_that_other_targets_and_tags_import() {
    if !go_and_bindgen_available() {
        return;
    }
    let (_dir, project) = scaffold(
        "\n[dependencies.go]\n\"lisette.test/platform\" = \"v1.0.0\"\n",
        PLATFORM_MAIN,
    );

    let synced = lis(&project, &["sync"]);
    let output = combined(&synced);
    assert!(synced.status.success(), "{output}");
    assert!(!output.contains("lisette.test/ignored"), "{output}");
    assert_eq!(
        go_dependencies(&project),
        "[dependencies.go]
\"lisette.test/platform\" = \"v1.0.0\"
\"lisette.test/tagonly\" = { version = \"v1.0.0\", via = [\"lisette.test/platform\"] }
\"lisette.test/windowsonly\" = { version = \"v1.0.0\", via = [\"lisette.test/platform\"] }
"
    );

    let windows = lis(&project, &["check", "--target", "windows/amd64"]);
    assert!(windows.status.success(), "{}", combined(&windows));
}

#[test]
fn add_names_a_local_module_that_only_a_windows_file_imports() {
    if !go_and_bindgen_available() {
        return;
    }
    let main = "import \"go:fmt\"\nimport \"go:lisette.test/locala\"\n\nfn main() {\n  fmt.Println(locala.Hello())\n}\n";
    let (dir, project) = scaffold("", main);
    let files: &[(&str, &str)] = &[
        ("b/go.mod", "module lisette.test/localb\n\ngo 1.21\n"),
        ("b/b.go", "package localb\n\ntype Value struct{ N int }\n"),
        (
            "a/go.mod",
            "module lisette.test/locala\n\ngo 1.21\n\nrequire lisette.test/localb v0.0.0\n\nreplace lisette.test/localb => ../b\n",
        ),
        (
            "a/a.go",
            "package locala\n\nfunc Hello() string { return \"hi\" }\n",
        ),
        (
            "a/a_windows.go",
            "package locala\n\nimport \"lisette.test/localb\"\n\nfunc Handle() localb.Value { return localb.Value{} }\n",
        ),
    ];
    for (name, content) in files {
        let path = dir.path().join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    let rejected = lis(&project, &["add", "--path", "../a"]);
    let output = combined(&rejected);
    assert!(!rejected.status.success(), "{output}");
    assert!(
        output.contains("`lisette.test/locala` needs `lisette.test/localb`"),
        "{output}"
    );

    for path in ["../b", "../a"] {
        let added = lis(&project, &["add", "--path", path]);
        assert!(added.status.success(), "{}", combined(&added));
    }

    let windows = lis(&project, &["check", "--target", "windows/amd64"]);
    assert!(windows.status.success(), "{}", combined(&windows));

    let run = lis(&project, &["run"]);
    assert!(run.status.success(), "{}", combined(&run));
    assert_eq!(String::from_utf8_lossy(&run.stdout), "hi\n");
}

#[test]
fn sync_adds_a_parent_that_only_another_target_reaches() {
    if !go_and_bindgen_available() {
        return;
    }
    let main = "import \"go:fmt\"\nimport \"go:lisette.test/diamond\"\n\nfn main() {\n  fmt.Println(diamond.Hello())\n}\n";
    let (_dir, project) = scaffold(
        "\n[dependencies.go]
\"lisette.test/diamond\" = \"v1.0.0\"
\"lisette.test/leaf\" = { version = \"v1.0.0\", via = [\"lisette.test/left\"] }
\"lisette.test/left\" = { version = \"v1.0.0\", via = [\"lisette.test/diamond\"] }
",
        main,
    );

    let synced = lis(&project, &["sync"]);
    assert!(synced.status.success(), "{}", combined(&synced));
    assert_eq!(
        go_dependencies(&project),
        "[dependencies.go]
\"lisette.test/diamond\" = \"v1.0.0\"
\"lisette.test/leaf\" = { version = \"v1.0.0\", via = [\"lisette.test/left\", \"lisette.test/right\"] }
\"lisette.test/left\" = { version = \"v1.0.0\", via = [\"lisette.test/diamond\"] }
\"lisette.test/right\" = { version = \"v1.0.0\", via = [\"lisette.test/diamond\"] }
"
    );
}

#[test]
fn sync_records_a_version_that_a_tagged_import_raises() {
    if !go_and_bindgen_available() {
        return;
    }
    let main = "import \"go:fmt\"\nimport \"go:lisette.test/drift\"\n\nfn main() {\n  fmt.Println(drift.Hello())\n}\n";
    let (_dir, project) = scaffold(
        "\n[dependencies.go]\n\"lisette.test/drift\" = \"v1.0.0\"\n",
        main,
    );

    let synced = lis(&project, &["sync"]);
    assert!(synced.status.success(), "{}", combined(&synced));
    assert_eq!(
        go_dependencies(&project),
        "[dependencies.go]
\"lisette.test/drift\" = \"v1.0.0\"
\"lisette.test/child\" = { version = \"v1.0.0\", via = [\"lisette.test/shared\"] }
\"lisette.test/shared\" = { version = \"v1.1.0\", via = [\"lisette.test/drift\", \"lisette.test/tagged\"] }
\"lisette.test/tagged\" = { version = \"v1.0.0\", via = [\"lisette.test/drift\"] }
"
    );

    let run = lis(&project, &["run"]);
    assert!(run.status.success(), "{}", combined(&run));
    assert_eq!(String::from_utf8_lossy(&run.stdout), "child\n");
}

#[test]
fn sync_follows_blank_imports() {
    if !go_and_bindgen_available() {
        return;
    }
    let main = "import _ \"go:lisette.test/platform\"\n\nfn main() {}\n";
    let (_dir, project) = scaffold(
        "\n[dependencies.go]\n\"lisette.test/platform\" = \"v1.0.0\"\n",
        main,
    );

    let synced = lis(&project, &["sync"]);
    assert!(synced.status.success(), "{}", combined(&synced));
    assert_eq!(
        go_dependencies(&project),
        "[dependencies.go]
\"lisette.test/platform\" = \"v1.0.0\"
\"lisette.test/tagonly\" = { version = \"v1.0.0\", via = [\"lisette.test/platform\"] }
\"lisette.test/windowsonly\" = { version = \"v1.0.0\", via = [\"lisette.test/platform\"] }
"
    );
}

#[test]
fn sync_removes_an_unused_direct_dependency_and_its_transitives() {
    if !go_and_bindgen_available() {
        return;
    }
    let (_dir, project) = scaffold(
        "\n[dependencies.go]
\"lisette.test/root\" = \"v1.0.0\"
\"lisette.test/mid\" = { version = \"v1.0.0\", via = [\"lisette.test/root\"] }
\"lisette.test/left\" = \"v1.0.0\"
\"lisette.test/leaf\" = { version = \"v1.0.0\", via = [\"lisette.test/left\"] }
",
        MAIN,
    );

    let synced = lis(&project, &["sync"]);
    let output = combined(&synced);
    assert!(synced.status.success(), "{output}");
    assert!(output.contains("− Removed lisette.test/left"), "{output}");
    assert!(output.contains("− Removed lisette.test/leaf"), "{output}");
    assert_eq!(go_dependencies(&project), RECONCILED_DEPENDENCIES);

    let before = fs::read_to_string(project.join("lisette.toml")).unwrap();
    let again = lis(&project, &["sync"]);
    assert!(
        combined(&again).contains("Manifest already in sync"),
        "{}",
        combined(&again)
    );
    assert_eq!(
        fs::read_to_string(project.join("lisette.toml")).unwrap(),
        before
    );
}

#[test]
fn sync_removes_an_orphan_via_cycle() {
    if !go_and_bindgen_available() {
        return;
    }
    let (_dir, project) = scaffold(
        "\n[dependencies.go]
\"lisette.test/root\" = \"v1.0.0\"
\"lisette.test/mid\" = { version = \"v1.0.0\", via = [\"lisette.test/root\"] }
\"lisette.test/left\" = { version = \"v1.0.0\", via = [\"lisette.test/right\"] }
\"lisette.test/right\" = { version = \"v1.0.0\", via = [\"lisette.test/left\"] }
",
        MAIN,
    );

    let synced = lis(&project, &["sync"]);
    assert!(synced.status.success(), "{}", combined(&synced));
    assert_eq!(go_dependencies(&project), RECONCILED_DEPENDENCIES);
}

#[test]
fn add_keeps_an_imported_via_cycle() {
    if !go_and_bindgen_available() {
        return;
    }
    let main = "import \"go:fmt\"\nimport \"go:lisette.test/left\"\n\nfn main() {\n  fmt.Println(left.Name())\n}\n";
    let cycle = "[dependencies.go]
\"lisette.test/left\" = { version = \"v1.0.0\", via = [\"lisette.test/right\"] }
\"lisette.test/right\" = { version = \"v1.0.0\", via = [\"lisette.test/left\"] }
\"lisette.test/leaf\" = { version = \"v1.0.0\", via = [\"lisette.test/left\"] }
";
    let (_dir, project) = scaffold(&format!("\n{cycle}"), main);

    let synced = lis(&project, &["sync"]);
    assert!(synced.status.success(), "{}", combined(&synced));
    assert_eq!(go_dependencies(&project), cycle);

    let added = lis(&project, &["add", "lisette.test/shared"]);
    assert!(added.status.success(), "{}", combined(&added));
    assert!(
        go_dependencies(&project).starts_with(cycle),
        "{}",
        go_dependencies(&project)
    );
}

#[test]
fn sync_demotes_a_reached_direct_dependency_and_keeps_its_version() {
    if !go_and_bindgen_available() {
        return;
    }
    let main = "import \"go:fmt\"\nimport \"go:lisette.test/diamond\"\n\nfn main() {\n  fmt.Println(diamond.Hello())\n}\n";
    let (_dir, project) = scaffold(
        "\n[dependencies.go]
\"lisette.test/diamond\" = \"v1.0.0\"
\"lisette.test/leaf\" = \"v1.1.0\"
\"lisette.test/left\" = { version = \"v1.0.0\", via = [\"lisette.test/diamond\"] }
\"lisette.test/right\" = { version = \"v1.0.0\", via = [\"lisette.test/diamond\"] }
",
        main,
    );

    let synced = lis(&project, &["sync"]);
    let output = combined(&synced);
    assert!(synced.status.success(), "{output}");
    assert!(
        output.contains("↓ Demoted lisette.test/leaf to transitive"),
        "{output}"
    );
    assert_eq!(
        go_dependencies(&project),
        "[dependencies.go]
\"lisette.test/diamond\" = \"v1.0.0\"
\"lisette.test/leaf\" = { version = \"v1.1.0\", via = [\"lisette.test/left\", \"lisette.test/right\"] }
\"lisette.test/left\" = { version = \"v1.0.0\", via = [\"lisette.test/diamond\"] }
\"lisette.test/right\" = { version = \"v1.0.0\", via = [\"lisette.test/diamond\"] }
"
    );

    let run = lis(&project, &["run"]);
    assert!(run.status.success(), "{}", combined(&run));
    assert_eq!(String::from_utf8_lossy(&run.stdout), "leaf\n");
}

#[test]
fn sync_keeps_a_dependency_that_only_external_tests_import() {
    if !go_and_bindgen_available() {
        return;
    }
    let (_dir, project) = scaffold(
        "\n[dependencies.go]
\"lisette.test/root\" = \"v1.0.0\"
\"lisette.test/mid\" = { version = \"v1.0.0\", via = [\"lisette.test/root\"] }
\"lisette.test/shared\" = \"v1.0.0\"
",
        MAIN,
    );
    fs::create_dir_all(project.join("tests")).unwrap();
    fs::write(
        project.join("tests/shared.test.lis"),
        "import \"go:lisette.test/shared\"\n\n#[test]\nfn names_shared() {\n  assert shared.Name() == \"shared\"\n}\n",
    )
    .unwrap();

    let synced = lis(&project, &["sync"]);
    let output = combined(&synced);
    assert!(synced.status.success(), "{output}");
    assert!(output.contains("Manifest already in sync"), "{output}");
}

#[test]
fn sync_keeps_an_unused_direct_dependency_when_the_go_scan_is_incomplete() {
    if !go_and_bindgen_available() {
        return;
    }
    let main = "import \"go:fmt\"\nimport \"go:lisette.test/windowsstdtypo\"\n\nfn main() {\n  fmt.Println(windowsstdtypo.Hello())\n}\n";
    let dependencies = "[dependencies.go]
\"lisette.test/windowsstdtypo\" = \"v1.0.0\"
\"lisette.test/shared\" = \"v1.0.0\"
";
    let (_dir, project) = scaffold(&format!("\n{dependencies}"), main);

    let synced = lis(&project, &["sync"]);
    let output = combined(&synced);
    assert!(synced.status.success(), "{output}");
    assert!(
        output.contains(
            "kept direct dependencies that no source file imports (`lisette.test/shared`)"
        ),
        "{output}"
    );
    assert_eq!(go_dependencies(&project), dependencies);
}

#[test]
fn sync_refuses_a_project_without_a_source_dir() {
    if !go_and_bindgen_available() {
        return;
    }
    let (_dir, project) = scaffold(ROOT_ONLY, MAIN);
    fs::remove_dir_all(project.join("src")).unwrap();

    let synced = lis(&project, &["sync"]);
    let output = combined(&synced);
    assert!(!synced.status.success(), "{output}");
    assert!(output.contains("Failed to read source"), "{output}");
    assert!(output.contains("/src`"), "{output}");
    assert_eq!(go_dependencies(&project), ROOT_ONLY.trim_start());
}

#[test]
fn add_reports_an_error_in_a_package_that_only_a_tag_reaches() {
    if !go_and_bindgen_available() {
        return;
    }
    let main = "import \"go:fmt\"\nimport \"go:lisette.test/taggedbroken\"\n\nfn main() {\n  fmt.Println(taggedbroken.Hello())\n}\n";
    let (_dir, project) = scaffold("", main);

    let added = lis(&project, &["add", "lisette.test/taggedbroken"]);
    let output = combined(&added);
    assert!(!added.status.success(), "{output}");
    assert!(output.contains("lisette.test/broken"), "{output}");
}

#[test]
fn add_reports_a_missing_standard_package_that_only_another_target_imports() {
    if !go_and_bindgen_available() {
        return;
    }
    for module in ["lisette.test/taggedstdtypo", "lisette.test/windowsstdtypo"] {
        let (_dir, project) = scaffold("", MAIN);

        let added = lis(&project, &["add", module]);
        let output = combined(&added);
        assert!(!added.status.success(), "{module}: {output}");
        assert!(
            output.contains("encoding/doesnotexist"),
            "{module}: {output}"
        );
    }
}

const TAGGED_MODULE: &[(&str, &str)] = &[
    ("plat/go.mod", "module lisette.test/plat\n\ngo 1.21\n"),
    (
        "plat/plat.go",
        "package plat\n\ntype Outer struct{ Inner }\n\nfunc Make() Outer { return Outer{} }\n",
    ),
    (
        "plat/inner_default.go",
        "//go:build !special\n\npackage plat\n\ntype Inner struct{ Normal int }\n",
    ),
    (
        "plat/inner_special.go",
        "//go:build special\n\npackage plat\n\ntype Inner struct{ Special int }\n",
    ),
];

const CGO_MODULE: &[(&str, &str)] = &[
    ("plat/go.mod", "module lisette.test/plat\n\ngo 1.21\n"),
    (
        "plat/plat.go",
        "package plat\n\ntype Outer struct{ Inner }\n\nfunc Make() Outer { return Outer{} }\n",
    ),
    (
        "plat/inner_cgo.go",
        "//go:build cgo\n\npackage plat\n\ntype Inner struct{ Normal int }\n",
    ),
    (
        "plat/inner_nocgo.go",
        "//go:build !cgo\n\npackage plat\n\ntype Inner struct{ NoCgo int }\n",
    ),
];

const READS_NORMAL: &str = "import \"go:fmt\"\nimport \"go:lisette.test/plat\"\n\nfn main() {\n  fmt.Println(plat.Make().Normal)\n}\n";

const REVIEW_HELP: &str = "help: Review the Go compiler output above";

fn scaffold_with_local_module(main: &str, module: &[(&str, &str)]) -> (tempfile::TempDir, PathBuf) {
    let (dir, project) = scaffold("", main);
    for (name, content) in module {
        let path = dir.path().join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }
    let added = lis(&project, &["add", "--path", "../plat"]);
    assert!(added.status.success(), "{}", combined(&added));
    (dir, project)
}

#[test]
fn a_trimpath_binary_holds_no_path_to_a_local_module() {
    if !go_and_bindgen_available() {
        return;
    }
    let main = "import \"go:fmt\"\nimport \"go:lisette.test/plat\"\n\nfn main() {\n  fmt.Println(plat.Name())\n}\n";
    let module: &[(&str, &str)] = &[
        ("plat/go.mod", "module lisette.test/plat\n\ngo 1.21\n"),
        (
            "plat/plat.go",
            "package plat\n\nfunc Name() string { return \"plat\" }\n",
        ),
    ];
    let (dir, project) = scaffold_with_local_module(main, module);

    let built = lis(
        &project,
        &["build", "--sourcemap", "--go-flags", "-trimpath"],
    );

    assert!(built.status.success(), "{}", combined(&built));
    let binary = fs::read(project.join("target/.lisette/bin/app")).unwrap();
    let folder = dir.path().file_name().unwrap().as_encoded_bytes();
    assert!(
        !binary.windows(folder.len()).any(|window| window == folder),
        "the binary must not name its project folder"
    );
}

#[test]
fn a_trimpath_panic_in_a_lisette_library_is_not_shown_in_a_file_of_the_project() {
    if !go_and_bindgen_available() {
        return;
    }
    let main = "import \"dep/src\"\n\nfn main() {\n  let _ = src.unrelated()\n}\n";
    let (dir, project) = scaffold("", main);
    fs::write(
        project.join("lisette.toml"),
        "[project]\nname = \"lisette.test/app\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    let library = dir.path().join("library");
    fs::create_dir_all(library.join("src")).unwrap();
    fs::write(
        library.join("lisette.toml"),
        "[project]\nname = \"lisette.test/app/src/dep\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    fs::write(
        library.join("src/helper.lis"),
        "pub fn explode(n: int) {\n  if n > 1 {\n    panic(\"library panic\")\n  }\n}\n",
    )
    .unwrap();
    let flags = ["--go-flags", "-trimpath"];
    let built = lis(&library, &["build", "--sourcemap", flags[0], flags[1]]);
    assert!(built.status.success(), "{}", combined(&built));
    fs::create_dir_all(project.join("src/dep/src")).unwrap();
    for unrelated in ["src/helper.lis", "src/dep/src/helper.lis"] {
        fs::write(
            project.join(unrelated),
            "pub fn unrelated() -> int {\n  let x = 1\n  let _ = x\n  x\n}\n",
        )
        .unwrap();
    }
    let added = lis(&project, &["add", "--path", "../library/target"]);
    assert!(added.status.success(), "{}", combined(&added));
    fs::write(
        project.join("src/main.test.lis"),
        "import \"go:lisette.test/app/src/dep\"\n\n#[test]\nfn explodes() {\n  dep.Explode(5)\n}\n",
    )
    .unwrap();

    let test = lis(&project, &["test", flags[0], flags[1]]);

    let out = combined(&test);
    assert!(
        out.contains("library panic") && !out.contains("helper.lis:3"),
        "{out}"
    );
}

#[test]
fn check_reports_one_error_for_a_go_package_that_cannot_be_type_checked() {
    if !go_and_bindgen_available() {
        return;
    }
    let main = "import \"go:lisette.test/plat\"\n\nstruct Client {\n  value: plat.Value,\n}\n\nfn main() {\n  let c = Client { value: plat.Make() }\n  let _ = c.value.N\n}\n";
    let module: &[(&str, &str)] = &[
        ("plat/go.mod", "module lisette.test/plat\n\ngo 1.21\n"),
        (
            "plat/plat.go",
            "package plat\n\ntype Value struct{ N int }\n\nvar broken int = \"text\"\n\nfunc Make() Value { return Value{} }\n",
        ),
    ];
    let (_dir, project) = scaffold_with_local_module(main, module);

    let checked = lis(&project, &["check"]);
    let output = combined(&checked);
    assert!(!checked.status.success(), "{output}");
    assert!(output.contains("resolve.unloadable_go_package"), "{output}");
    assert!(
        output.contains("Go reports for `lisette.test/plat`: cannot use \"text\""),
        "{output}"
    );
    assert!(output.contains("1 error"), "{output}");
}

#[test]
fn run_writes_through_the_type_argument_of_a_go_generic_struct() {
    if !go_and_bindgen_available() {
        return;
    }
    let main = "import \"go:fmt\"\nimport \"go:lisette.test/plat\"\n\nfn main() {\n  let mut cell = plat.Cell { Name: \"a\", Value: plat.Buffer { Data: [\"old\"] } }\n  plat.Mutate(&cell)\n  let mut holder = plat.Holder { Value: cell }\n  fmt.Println(holder.Value.Value.Data[0])\n  holder.Value.Value.Data[0] = \"lisette\"\n  fmt.Println(holder.Value.Value.Data[0])\n}\n";
    let module: &[(&str, &str)] = &[
        ("plat/go.mod", "module lisette.test/plat\n\ngo 1.21\n"),
        (
            "plat/plat.go",
            "package plat\n\ntype Buffer struct{ Data []string }\n\ntype Cell[T any] struct {\n\tName  string\n\tValue T\n}\n\ntype Holder struct{ Value Cell[Buffer] }\n\ntype List []Cell[Buffer]\n\nfunc Mutate(cell *Cell[Buffer]) { cell.Value.Data[0] = \"go\" }\n",
        ),
    ];
    let (_dir, project) = scaffold_with_local_module(main, module);

    let run = lis(&project, &["run"]);
    let output = combined(&run);
    assert!(run.status.success(), "{output}");
    assert!(output.contains("go\nlisette\n"), "{output}");
}

#[test]
fn check_reports_an_unloadable_package_that_a_typedef_imports() {
    if !go_and_bindgen_available() {
        return;
    }
    let main = "import \"go:fmt\"\nimport \"go:lisette.test/plat/outer\"\n\nfn main() {\n  let v = outer.Make()\n  fmt.Println(v.N)\n}\n";
    let module: &[(&str, &str)] = &[
        ("plat/go.mod", "module lisette.test/plat\n\ngo 1.21\n"),
        (
            "plat/inner/inner.go",
            "package inner\n\ntype Value struct{ N int }\n\nvar broken int = \"text\"\n",
        ),
        (
            "plat/outer/outer.go",
            "package outer\n\nimport \"lisette.test/plat/inner\"\n\nfunc Make() inner.Value { return inner.Value{} }\n",
        ),
    ];
    let (_dir, project) = scaffold_with_local_module(main, module);

    let checked = lis(&project, &["check"]);
    let output = combined(&checked);
    assert!(!checked.status.success(), "{output}");
    assert!(
        output.contains("Go reports for `lisette.test/plat/inner`"),
        "{output}"
    );
    assert!(output.contains("1 error"), "{output}");
}

#[test]
fn build_that_passes_without_a_tag_names_the_tag() {
    if !go_and_bindgen_available() {
        return;
    }
    let (_dir, project) = scaffold_with_local_module(READS_NORMAL, TAGGED_MODULE);

    let built = lis(
        &project,
        &["build", "--go-flags", "-trimpath -tags special"],
    );
    let output = combined(&built);
    assert!(!built.status.success(), "{output}");
    assert!(
        output.contains(
            "help: The build passes without `-tags special`, and Lisette checks Go packages without it."
        ),
        "{output}"
    );
}

#[test]
fn library_build_that_passes_without_a_tag_names_the_tag() {
    if !go_and_bindgen_available() {
        return;
    }
    let (_dir, project) = scaffold(ROOT_ONLY, MAIN);
    fs::remove_file(project.join("src/main.lis")).unwrap();
    fs::write(
        project.join("src/app.lis"),
        "import \"go:lisette.test/buildtag\"\n\npub fn normal() -> int {\n  buildtag.Make().Normal\n}\n",
    )
    .unwrap();
    let added = lis(&project, &["add", "lisette.test/buildtag"]);
    assert!(added.status.success(), "{}", combined(&added));

    let built = lis(&project, &["build", "--go-flags", "-tags=special"]);
    let output = combined(&built);
    assert!(!built.status.success(), "{output}");
    assert!(
        output.contains("help: The build passes without `-tags=special`"),
        "{output}"
    );
}

#[test]
fn build_that_fails_only_at_its_output_path_keeps_the_review_help() {
    if !go_and_bindgen_available() {
        return;
    }
    let main = "import \"go:fmt\"\nimport \"go:lisette.test/plat\"\n\nfn main() {\n  fmt.Println(plat.Make())\n}\n";
    let (dir, project) = scaffold_with_local_module(main, TAGGED_MODULE);
    let blocker = dir.path().join("blocker");
    fs::write(&blocker, "").unwrap();
    let output_path = blocker.join("app");

    let built = lis(
        &project,
        &[
            "build",
            "--go-flags",
            &format!(
                "-tags=special -o '{}'",
                output_path.display().to_string().replace('\'', "'\\''")
            ),
        ],
    );
    let output = combined(&built);
    assert!(!built.status.success(), "{output}");
    assert!(output.contains(REVIEW_HELP), "{output}");
}

#[test]
fn build_that_passes_with_cgo_on_names_cgo() {
    if !go_and_bindgen_available() {
        return;
    }
    let (_dir, project) = scaffold_with_local_module(READS_NORMAL, CGO_MODULE);

    let built = lis_with_env(&project, &["build"], &[("CGO_ENABLED", "0")]);
    let output = combined(&built);
    assert!(!built.status.success(), "{output}");
    assert!(
        output.contains(
            "help: The build passes with `CGO_ENABLED=1`, and Lisette checks Go packages with cgo on."
        ),
        "{output}"
    );
}

#[test]
fn build_that_fails_without_a_tag_keeps_the_review_help() {
    if !go_and_bindgen_available() {
        return;
    }
    let main = "import \"go:fmt\"\nimport \"go:lisette.test/plat\"\n\nfn main() {\n  fmt.Println(plat.Make())\n}\n";
    let (_dir, project) = scaffold_with_local_module(main, TAGGED_MODULE);

    let built = lis(
        &project,
        &["build", "--go-flags", "-tags=special -ldflags=-unknownflag"],
    );
    let output = combined(&built);
    assert!(!built.status.success(), "{output}");
    assert!(output.contains(REVIEW_HELP), "{output}");
}

const NESTED_DEPENDENCIES: &str = "[dependencies.go]
\"lisette.test/nest\" = \"v1.0.0\"
\"lisette.test/nest/inner\" = \"v1.0.0\"
";

const SPLIT_REASON: &str = "`lisette.test/split/inner/extra` comes from module `lisette.test/split`, under the path of the declared module `lisette.test/split/inner`";

#[test]
fn add_declares_a_nested_module_next_to_its_parent() {
    if !go_and_bindgen_available() {
        return;
    }
    let main = "import _ \"go:lisette.test/nest\"\nimport _ \"go:lisette.test/nest/inner\"\n\nfn main() {}\n";
    let (_dir, project) = scaffold("", main);

    for module in ["lisette.test/nest", "lisette.test/nest/inner"] {
        let added = lis(&project, &["add", module]);
        assert!(added.status.success(), "{}", combined(&added));
    }
    assert_eq!(go_dependencies(&project), NESTED_DEPENDENCIES);

    let synced = lis(&project, &["sync"]);
    let output = combined(&synced);
    assert!(synced.status.success(), "{output}");
    assert!(output.contains("already in sync"), "{output}");
}

#[test]
fn add_keeps_the_replacement_of_the_parent_of_a_nested_module() {
    if !go_and_bindgen_available() {
        return;
    }
    let (_dir, project) = scaffold(
        "\n[dependencies.go]\n\"lisette.test/forked\" = { replacement = \"lisette.test/forkedfork@v1.0.0\" }\n",
        "fn main() {}\n",
    );
    fs::create_dir_all(project.join("tests")).unwrap();
    fs::write(
        project.join("tests/inner.test.lis"),
        "import \"go:lisette.test/forked/inner\"\n\n#[test]\nfn calls_the_fork() {\n  assert inner.Value() == 1\n}\n",
    )
    .unwrap();

    let added = lis(&project, &["add", "lisette.test/forked/inner"]);
    assert!(added.status.success(), "{}", combined(&added));

    let tested = lis(&project, &["test"]);
    let output = combined(&tested);
    assert!(tested.status.success(), "{output}");
    assert!(output.contains("calls_the_fork"), "{output}");
}

#[test]
fn check_refuses_a_typedef_that_a_parent_provides_under_a_nested_module_path() {
    if !go_and_bindgen_available() {
        return;
    }
    let (_dir, project) = scaffold(
        "\n[dependencies.go]\n\"lisette.test/split\" = \"v1.0.0\"\n\"lisette.test/split/inner\" = \"v1.0.0\"\n",
        "import \"go:lisette.test/split/inner/extra\"\n\nfn main() {\n  let _ = extra.Value { N: 1 }\n}\n",
    );

    let checked = lis(&project, &["check"]);
    let output = combined(&checked);
    assert!(!checked.status.success(), "{output}");
    assert!(output.contains(SPLIT_REASON), "{output}");
}

#[test]
fn add_refuses_a_package_that_a_parent_provides_under_a_nested_module_path() {
    if !go_and_bindgen_available() {
        return;
    }
    let dependencies = "[dependencies.go]
\"lisette.test/split/inner\" = \"v1.0.0\"
";
    let (_dir, project) = scaffold(&format!("\n{dependencies}"), "fn main() {}\n");

    let added = lis(&project, &["add", "lisette.test/split/inner/extra@v1.0.0"]);
    let output = combined(&added);
    assert!(!added.status.success(), "{output}");
    assert!(output.contains("Not supported yet"), "{output}");
    assert!(output.contains(SPLIT_REASON), "{output}");
    assert_eq!(go_dependencies(&project), dependencies);
}

#[test]
fn add_refuses_a_package_under_a_nested_module_that_reconciliation_declares() {
    if !go_and_bindgen_available() {
        return;
    }
    let (_dir, project) = scaffold("", "fn main() {}\n");

    let added = lis(
        &project,
        &["add", "lisette.test/newchild/inner/extra@v1.0.0"],
    );
    let output = combined(&added);
    assert!(!added.status.success(), "{output}");
    assert!(output.contains("Not supported yet"), "{output}");
    assert!(
        output.contains("`lisette.test/newchild/inner/extra` comes from module `lisette.test/newchild`, under the path of the declared module `lisette.test/newchild/inner`"),
        "{output}"
    );
    let manifest = fs::read_to_string(project.join("lisette.toml")).unwrap();
    assert!(!manifest.contains("[dependencies.go]"), "{manifest}");
}

#[test]
fn add_keeps_a_replacement_when_upstream_does_not_own_the_package() {
    if !go_and_bindgen_available() {
        return;
    }
    let dependencies = "[dependencies.go]
\"lisette.test/retry\" = { replacement = \"lisette.test/retryfork@v1.0.0\" }
";
    let (_dir, project) = scaffold(&format!("\n{dependencies}"), "fn main() {}\n");

    let added = lis(&project, &["add", "lisette.test/retry/inner/extra@v1.0.0"]);
    let output = combined(&added);
    assert!(added.status.success(), "{output}");
    assert_eq!(go_dependencies(&project), dependencies);

    fs::write(
        project.join("src/main.lis"),
        "import \"go:lisette.test/retry/inner/extra\"\n\nfn main() {\n  let _ = extra.Value { N: 1 }\n}\n",
    )
    .unwrap();
    let synced = lis(&project, &["sync"]);
    assert!(synced.status.success(), "{}", combined(&synced));
    assert_eq!(go_dependencies(&project), dependencies);
    let checked = lis(&project, &["check"]);
    assert!(checked.status.success(), "{}", combined(&checked));
}

#[test]
fn add_of_a_replaced_module_returns_it_to_upstream() {
    if !go_and_bindgen_available() {
        return;
    }
    let (_dir, project) = scaffold(
        "\n[dependencies.go]\n\"lisette.test/forked\" = { replacement = \"lisette.test/forkedfork@v1.0.0\" }\n",
        "fn main() {}\n",
    );

    let added = lis(&project, &["add", "lisette.test/forked@v1.0.0"]);
    assert!(added.status.success(), "{}", combined(&added));
    assert_eq!(
        go_dependencies(&project),
        "[dependencies.go]\n\"lisette.test/forked\" = \"v1.0.0\"\n"
    );
}

#[test]
fn add_of_a_replaced_module_fails_on_a_version_that_upstream_lacks() {
    if !go_and_bindgen_available() {
        return;
    }
    let dependencies = "[dependencies.go]
\"lisette.test/forked\" = { replacement = \"lisette.test/forkedfork@v1.0.0\" }
";
    let (_dir, project) = scaffold(&format!("\n{dependencies}"), "fn main() {}\n");

    let added = lis(&project, &["add", "lisette.test/forked@v1.9.9"]);
    let output = combined(&added);
    assert!(!added.status.success(), "{output}");
    assert!(output.contains("v1.9.9"), "{output}");
    assert_eq!(go_dependencies(&project), dependencies);
}

#[test]
fn add_keeps_a_replacement_for_a_package_that_only_the_fork_has() {
    if !go_and_bindgen_available() {
        return;
    }
    let dependencies = "[dependencies.go]
\"lisette.test/lone\" = { replacement = \"lisette.test/lonefork@v1.0.0\" }
";
    let (_dir, project) = scaffold(&format!("\n{dependencies}"), "fn main() {}\n");

    let added = lis(&project, &["add", "lisette.test/lone/forkonly@v1.0.0"]);
    assert!(added.status.success(), "{}", combined(&added));
    assert_eq!(go_dependencies(&project), dependencies);
}

#[test]
fn check_prints_one_warm_line_when_it_refuses_a_typedef() {
    if !go_and_bindgen_available() {
        return;
    }
    let (_dir, project) = scaffold(
        "\n[dependencies.go]\n\"lisette.test/split\" = \"v1.0.0\"\n\"lisette.test/split/inner\" = \"v1.0.0\"\n",
        "import \"go:lisette.test/split/inner/extra\"\n\nfn main() {\n  let _ = extra.Value { N: 1 }\n}\n",
    );

    let checked = lis(&project, &["check"]);
    let output = combined(&checked);
    assert!(!checked.status.success(), "{output}");
    assert_eq!(
        output.matches("Generating typedefs for").count(),
        1,
        "{output}"
    );
}

#[test]
fn add_of_a_replaced_module_fails_when_upstream_does_not_download() {
    if !go_and_bindgen_available() {
        return;
    }
    let dependencies = "[dependencies.go]
\"lisette.test/nozip\" = { replacement = \"lisette.test/nozipfork@v1.0.0\" }
";
    let (_dir, project) = scaffold(&format!("\n{dependencies}"), "fn main() {}\n");

    let added = lis(&project, &["add", "lisette.test/nozip@v1.0.0"]);
    let output = combined(&added);
    assert!(!added.status.success(), "{output}");
    assert_eq!(go_dependencies(&project), dependencies);
}

#[test]
fn add_keeps_the_fork_when_only_upstream_has_the_package() {
    if !go_and_bindgen_available() {
        return;
    }
    let dependencies = "[dependencies.go]
\"lisette.test/wide\" = { replacement = \"lisette.test/narrowfork@v1.0.0\" }
";
    let (_dir, project) = scaffold(&format!("\n{dependencies}"), "fn main() {}\n");

    let added = lis(&project, &["add", "lisette.test/wide/more@v1.0.0"]);
    let output = combined(&added);
    assert!(!added.status.success(), "{output}");
    assert!(output.contains("does not contain package"), "{output}");
    assert_eq!(go_dependencies(&project), dependencies);
}

#[test]
fn script_add_refuses_a_package_that_a_parent_provides_under_a_nested_module_path() {
    if !go_and_bindgen_available() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let script = dir.path().join("script.lis");
    let source =
        "// [dependencies.go]\n// \"lisette.test/split/inner\" = \"v1.0.0\"\n\nfn main() {}\n";
    fs::write(&script, source).unwrap();

    let added = lis(
        dir.path(),
        &[
            "add",
            "--script",
            "script.lis",
            "lisette.test/split/inner/extra@v1.0.0",
        ],
    );
    let output = combined(&added);
    assert!(!added.status.success(), "{output}");
    assert!(output.contains("Not supported yet"), "{output}");
    assert!(output.contains(SPLIT_REASON), "{output}");
    assert_eq!(fs::read_to_string(&script).unwrap(), source);
}

const SPLIT_IMPORTS: &str = "import _ \"go:lisette.test/split/inner\"\nimport _ \"go:lisette.test/split/inner/extra\"\n\nfn main() {}\n";

#[test]
fn sync_refuses_a_package_that_a_parent_provides_under_a_nested_module_path() {
    if !go_and_bindgen_available() {
        return;
    }
    let dependencies = "[dependencies.go]
\"lisette.test/split\" = \"v1.0.0\"
\"lisette.test/split/inner\" = \"v1.0.0\"
";
    let (_dir, project) = scaffold(&format!("\n{dependencies}"), SPLIT_IMPORTS);

    let synced = lis(&project, &["sync"]);
    let output = combined(&synced);
    assert!(!synced.status.success(), "{output}");
    assert!(output.contains("Not supported yet"), "{output}");
    assert!(output.contains(SPLIT_REASON), "{output}");
    assert_eq!(go_dependencies(&project), dependencies);
}

#[test]
fn sync_keeps_a_transitive_parent_that_provides_an_import_until_go_resolves_it() {
    if !go_and_bindgen_available() {
        return;
    }
    let dependencies = "[dependencies.go]
\"lisette.test/split\" = { version = \"v1.0.0\", via = [\"lisette.test/gone\"] }
\"lisette.test/split/inner\" = \"v1.0.0\"
";
    let (_dir, project) = scaffold(&format!("\n{dependencies}"), SPLIT_IMPORTS);

    let synced = lis(&project, &["sync"]);
    let output = combined(&synced);
    assert!(!synced.status.success(), "{output}");
    assert!(output.contains(SPLIT_REASON), "{output}");
    assert_eq!(
        go_dependencies(&project),
        "[dependencies.go]
\"lisette.test/split\" = \"v1.0.0\"
\"lisette.test/split/inner\" = \"v1.0.0\"
"
    );
}

const LOOP_SHARED_UPGRADE: (&str, &str, &[(&str, &str)]) = (
    "lisette.test/loopshared",
    "v1.1.0",
    &[
        ("go.mod", "module lisette.test/loopshared\n\ngo 1.21\n"),
        ("loopshared.go", "package loopshared\n"),
    ],
);

const LOOP_UNUSED_UPGRADE: (&str, &str, &[(&str, &str)]) = (
    "lisette.test/loopunused",
    "v1.1.0",
    &[
        ("go.mod", "module lisette.test/loopunused\n\ngo 1.21\n"),
        ("loopunused.go", "package loopunused\n"),
    ],
);

const GROWS_UPGRADE: (&str, &str, &[(&str, &str)]) = (
    "lisette.test/grows",
    "v1.1.0",
    &[
        ("go.mod", "module lisette.test/grows\n\ngo 1.21\n"),
        (
            "grows.go",
            "package grows\n\nfunc Name() string { return \"grows\" }\n",
        ),
        (
            "extra/extra.go",
            "package extra\n\nfunc Name() string { return \"extra\" }\n",
        ),
    ],
);

const NEEDSNEWER_OLDER: (&str, &str, &[(&str, &str)]) = (
    "lisette.test/needsnewer",
    "v0.9.0",
    &[
        (
            "go.mod",
            "module lisette.test/needsnewer\n\ngo 1.21\n\nrequire lisette.test/grows v1.0.0\n",
        ),
        (
            "needsnewer.go",
            "package needsnewer\n\nimport \"lisette.test/grows\"\n\nfunc Name() string { return grows.Name() }\n",
        ),
    ],
);

const SYNCED_DEPENDENCIES: &str = "[dependencies.go]
\"lisette.test/mid\" = { version = \"v1.0.0\", via = [\"lisette.test/root\"] }
\"lisette.test/root\" = \"v1.0.0\"
";

#[test]
fn sync_adds_a_missing_module_with_its_transitives() {
    if !go_and_bindgen_available() {
        return;
    }
    let (_dir, project) = scaffold("", MAIN);

    let synced = lis(&project, &["sync"]);
    let output = combined(&synced);
    assert!(synced.status.success(), "{output}");
    assert!(
        output.contains("+ Added lisette.test/root v1.0.0"),
        "{output}"
    );
    assert!(
        output.contains("+ Added lisette.test/mid v1.0.0"),
        "{output}"
    );
    assert_eq!(go_dependencies(&project), SYNCED_DEPENDENCIES);

    let run = lis(&project, &["run"]);
    assert!(run.status.success(), "{}", combined(&run));
    assert_eq!(String::from_utf8_lossy(&run.stdout), "7\n");

    let again = lis(&project, &["sync"]);
    let output = combined(&again);
    assert!(again.status.success(), "{output}");
    assert!(output.contains("Manifest already in sync"), "{output}");
}

#[test]
fn sync_adds_a_missing_module_at_the_version_that_go_selects() {
    if !go_and_bindgen_available() {
        return;
    }
    let main =
        "import _ \"go:lisette.test/left\"\nimport _ \"go:lisette.test/leaf\"\n\nfn main() {}\n";
    let (_dir, project) = scaffold(
        "\n[dependencies.go]\n\"lisette.test/left\" = \"v1.0.0\"\n",
        main,
    );

    let synced = lis(&project, &["sync"]);
    assert!(synced.status.success(), "{}", combined(&synced));
    assert_eq!(
        go_dependencies(&project),
        "[dependencies.go]
\"lisette.test/left\" = \"v1.0.0\"
\"lisette.test/leaf\" = { version = \"v1.0.0\", via = [\"lisette.test/left\"] }
"
    );
}

#[test]
fn sync_adds_one_entry_for_two_imports_from_one_module() {
    if !go_and_bindgen_available() {
        return;
    }
    let main = "import _ \"go:lisette.test/mid/used\"\nimport _ \"go:lisette.test/mid/unused\"\n\nfn main() {}\n";
    let (_dir, project) = scaffold("", main);

    let synced = lis(&project, &["sync"]);
    assert!(synced.status.success(), "{}", combined(&synced));
    assert_eq!(
        go_dependencies(&project),
        "[dependencies.go]
\"lisette.test/mid\" = \"v1.0.0\"
\"lisette.test/unreached\" = { version = \"v1.0.0\", via = [\"lisette.test/mid\"] }
"
    );
}

#[test]
fn sync_adds_a_missing_module_that_only_external_tests_import() {
    if !go_and_bindgen_available() {
        return;
    }
    let (_dir, project) = scaffold("", "fn main() {}\n");
    fs::create_dir_all(project.join("tests")).unwrap();
    fs::write(
        project.join("tests/origin.test.lis"),
        "import \"go:lisette.test/root\"\n\n#[test]\nfn origin_is_seven() {\n  assert root.Origin().X == 7\n}\n",
    )
    .unwrap();

    let synced = lis(&project, &["sync"]);
    assert!(synced.status.success(), "{}", combined(&synced));
    assert_eq!(go_dependencies(&project), SYNCED_DEPENDENCIES);
}

#[test]
fn sync_adds_a_missing_import_and_demotes_a_reached_direct_dependency() {
    if !go_and_bindgen_available() {
        return;
    }
    let main = "import _ \"go:lisette.test/left\"\n\nfn main() {}\n";
    let (_dir, project) = scaffold(
        "\n[dependencies.go]\n\"lisette.test/leaf\" = \"v1.1.0\"\n",
        main,
    );

    let synced = lis(&project, &["sync"]);
    let output = combined(&synced);
    assert!(synced.status.success(), "{output}");
    assert!(output.contains("+ Added lisette.test/left"), "{output}");
    assert!(
        output.contains("↓ Demoted lisette.test/leaf to transitive"),
        "{output}"
    );
    assert_eq!(
        go_dependencies(&project),
        "[dependencies.go]
\"lisette.test/leaf\" = { version = \"v1.1.0\", via = [\"lisette.test/left\"] }
\"lisette.test/left\" = \"v1.0.0\"
"
    );
}

#[test]
fn sync_reports_a_version_that_a_missing_module_raises() {
    if !go_and_bindgen_available() {
        return;
    }
    let main = "import _ \"go:lisette.test/shared\"\nimport _ \"go:lisette.test/tagged\"\n\nfn main() {}\n";
    let (_dir, project) = scaffold(
        "\n[dependencies.go]\n\"lisette.test/shared\" = \"v1.0.0\"\n",
        main,
    );

    let synced = lis(&project, &["sync"]);
    let output = combined(&synced);
    assert!(synced.status.success(), "{output}");
    assert!(
        output.contains("↑ Upgraded lisette.test/shared v1.0.0 → v1.1.0"),
        "{output}"
    );
    assert_eq!(
        go_dependencies(&project),
        "[dependencies.go]
\"lisette.test/shared\" = \"v1.1.0\"
\"lisette.test/child\" = { version = \"v1.0.0\", via = [\"lisette.test/shared\"] }
\"lisette.test/tagged\" = \"v1.0.0\"
"
    );
}

#[test]
fn sync_retries_typedefs_after_a_version_change_alone() {
    if !go_and_bindgen_available() {
        return;
    }
    let main = "import \"go:fmt\"\nimport _ \"go:lisette.test/needsnewer\"\nimport \"go:lisette.test/grows/extra\"\n\nfn main() {\n  fmt.Println(extra.Name())\n}\n";
    let (_dir, project) = scaffold(
        "\n[dependencies.go]\n\"lisette.test/grows\" = \"v1.0.0\"\n\"lisette.test/needsnewer\" = \"v1.0.0\"\n",
        main,
    );

    let synced = lis(&project, &["sync"]);
    let output = combined(&synced);
    assert!(synced.status.success(), "{output}");
    assert!(
        output.contains("↑ Upgraded lisette.test/grows v1.0.0 → v1.1.0"),
        "{output}"
    );

    let run = lis(&project, &["run"]);
    assert!(run.status.success(), "{}", combined(&run));
    assert_eq!(String::from_utf8_lossy(&run.stdout), "extra\n");
}

#[test]
fn sync_keeps_a_pinned_version_that_typedef_generation_lowers() {
    if !go_and_bindgen_available() {
        return;
    }
    let (_dir, project) = scaffold(
        "\n[dependencies.go]\n\"lisette.test/grows\" = \"v1.0.0\"\n\"lisette.test/needsnewer\" = \"v1.0.0\"\n",
        "fn main() {}\n",
    );
    fs::create_dir_all(project.join("tests")).unwrap();
    fs::write(
        project.join("tests/grows.test.lis"),
        "import _ \"go:lisette.test/needsnewer\"\nimport \"go:lisette.test/grows\"\n\n#[test]\nfn grows_has_a_name() {\n  assert grows.Name() == \"grows\"\n}\n",
    )
    .unwrap();

    let synced = lis(&project, &["sync"]);
    assert!(synced.status.success(), "{}", combined(&synced));
    assert_eq!(
        go_dependencies(&project),
        "[dependencies.go]
\"lisette.test/grows\" = \"v1.1.0\"
\"lisette.test/needsnewer\" = \"v1.0.0\"
"
    );
}

#[test]
fn sync_fails_on_an_import_that_no_module_provides() {
    if !go_and_bindgen_available() {
        return;
    }
    let main = "import \"go:fmt\"\nimport \"go:lisette.test/root\"\nimport _ \"go:lisette.test/nope\"\n\nfn main() {\n  fmt.Println(root.Origin().X)\n}\n";
    let (_dir, project) = scaffold(&format!("\n{RECONCILED_DEPENDENCIES}"), main);

    let synced = lis(&project, &["sync"]);
    let output = combined(&synced);
    assert!(!synced.status.success(), "{output}");
    assert!(output.contains("Unresolved Go import"), "{output}");
    assert!(output.contains("`lisette.test/nope`"), "{output}");
    assert!(
        output.contains(
            "help: Fix the import path. For a local Go module, run `lis add --path <dir>`"
        ),
        "{output}"
    );
    assert_eq!(go_dependencies(&project), RECONCILED_DEPENDENCIES);
}

#[test]
fn sync_fails_on_a_package_that_its_module_does_not_contain() {
    if !go_and_bindgen_available() {
        return;
    }
    let main = "import \"go:fmt\"\nimport \"go:lisette.test/root\"\nimport _ \"go:lisette.test/root/nope\"\n\nfn main() {\n  fmt.Println(root.Origin().X)\n}\n";
    let (_dir, project) = scaffold(&format!("\n{RECONCILED_DEPENDENCIES}"), main);

    let synced = lis(&project, &["sync"]);
    let output = combined(&synced);
    assert!(!synced.status.success(), "{output}");
    assert!(
        output.contains("Module `lisette.test/root` exists but does not contain package `lisette.test/root/nope`"),
        "{output}"
    );
    assert!(output.contains("help: Fix the import path\n"), "{output}");
    assert_eq!(go_dependencies(&project), RECONCILED_DEPENDENCIES);
}

#[test]
fn sync_fails_on_an_internal_import_that_no_module_provides() {
    if !go_and_bindgen_available() {
        return;
    }
    let main = "import \"go:fmt\"\nimport \"go:lisette.test/root\"\nimport _ \"go:lisette.test/mid/internal/missing\"\n\nfn main() {\n  fmt.Println(root.Origin().X)\n}\n";
    let (_dir, project) = scaffold(&format!("\n{RECONCILED_DEPENDENCIES}"), main);

    let synced = lis(&project, &["sync"]);
    let output = combined(&synced);
    assert!(!synced.status.success(), "{output}");
    assert!(
        output.contains("`lisette.test/mid/internal/missing`"),
        "{output}"
    );
    assert_eq!(go_dependencies(&project), RECONCILED_DEPENDENCIES);
}

#[test]
fn sync_fails_on_an_internal_package_of_another_module() {
    if !go_and_bindgen_available() {
        return;
    }
    let main = "import _ \"go:lisette.test/hidden/internal/secret\"\n\nfn main() {}\n";
    let (_dir, project) = scaffold("", main);

    let synced = lis(&project, &["sync"]);
    let output = combined(&synced);
    assert!(!synced.status.success(), "{output}");
    assert!(
        output.contains(
            "`lisette.test/hidden/internal/secret` is an `internal` package, and Go lets only code under `lisette.test/hidden` import it"
        ),
        "{output}"
    );
    assert!(output.contains("help: Fix the import path\n"), "{output}");
    let manifest = fs::read_to_string(project.join("lisette.toml")).unwrap();
    assert!(!manifest.contains("lisette.test/hidden"), "{manifest}");
}

#[test]
fn add_refuses_an_internal_package() {
    let (_dir, project) = scaffold("", "fn main() {}\n");
    let added = lis(&project, &["add", "lisette.test/hidden/internal/secret"]);
    let output = combined(&added);
    assert!(!added.status.success(), "{output}");
    assert!(
        output.contains(
            "`lisette.test/hidden/internal/secret` is an `internal` package, and Go lets only code under `lisette.test/hidden` import it"
        ),
        "{output}"
    );
    let manifest = fs::read_to_string(project.join("lisette.toml")).unwrap();
    assert!(!manifest.contains("lisette.test/hidden"), "{manifest}");
}

#[test]
fn check_reports_an_undeclared_internal_package_as_internal() {
    let main = "import _ \"go:lisette.test/hidden/internal/secret\"\n\nfn main() {}\n";
    let (_dir, project) = scaffold("", main);
    let checked = lis(&project, &["check"]);
    let output = combined(&checked);
    assert!(!checked.status.success(), "{output}");
    assert!(output.contains("resolve.internal_go_package"), "{output}");
    assert!(!output.contains("resolve.undeclared_go_import"), "{output}");
}

#[test]
fn check_accepts_an_internal_package_under_the_project_module() {
    if !go_and_bindgen_available() {
        return;
    }
    let main = "import \"go:fmt\"\nimport \"go:lisette.test/hidden/internal/secret\"\n\nfn main() {\n  fmt.Println(secret.Value { N: 1 }.N)\n}\n";
    let (_dir, project) = scaffold(
        "\n[dependencies.go]\n\"lisette.test/hidden\" = \"v1.0.0\"\n",
        main,
    );
    let manifest = fs::read_to_string(project.join("lisette.toml"))
        .unwrap()
        .replace("name = \"app\"", "name = \"lisette.test/hidden/app\"");
    fs::write(project.join("lisette.toml"), manifest).unwrap();

    let checked = lis(&project, &["check"]);
    let output = combined(&checked);
    assert!(checked.status.success(), "{output}");
}

#[test]
fn script_sync_lists_imports_that_no_declared_module_contains() {
    let dir = tempfile::tempdir().unwrap();
    let script = dir.path().join("script.lis");
    let source = "// [dependencies.go]\n// \"lisette.test/root\" = \"v1.0.0\"\n\nimport _ \"go:lisette.test/root\"\nimport _ \"go:lisette.test/grows\"\n\nfn main() {}\n";
    fs::write(&script, source).unwrap();

    let synced = lis(dir.path(), &["sync", "--script", "script.lis"]);
    let output = combined(&synced);
    assert!(!synced.status.success(), "{output}");
    assert!(!output.contains("already in sync"), "{output}");
    assert!(
        output.contains(
            "`lisette.test/grows` is in no module of `[dependencies.go]`. Run `lis add --script script.lis lisette.test/grows` to add its module"
        ),
        "{output}"
    );
    assert!(
        !output.contains("`lisette.test/root` is in no module"),
        "{output}"
    );
    assert_eq!(fs::read_to_string(&script).unwrap(), source);
}

#[test]
fn script_sync_reports_an_internal_import() {
    let dir = tempfile::tempdir().unwrap();
    let script = dir.path().join("script.lis");
    let source = "// [dependencies.go]\n// \"lisette.test/hidden\" = \"v1.0.0\"\n\nimport _ \"go:lisette.test/hidden/internal/secret\"\n\nfn main() {}\n";
    fs::write(&script, source).unwrap();

    let synced = lis(dir.path(), &["sync", "--script", "script.lis"]);
    let output = combined(&synced);
    assert!(!synced.status.success(), "{output}");
    assert!(!output.contains("already in sync"), "{output}");
    assert!(
        output.contains(
            "`lisette.test/hidden/internal/secret` is an `internal` package, and Go lets only code under `lisette.test/hidden` import it"
        ),
        "{output}"
    );
}

#[test]
fn sync_declares_a_nested_module_next_to_its_parent() {
    if !go_and_bindgen_available() {
        return;
    }
    let main = "import _ \"go:lisette.test/nest\"\nimport _ \"go:lisette.test/nest/inner\"\n\nfn main() {}\n";
    let (_dir, project) = scaffold(
        "\n[dependencies.go]\n\"lisette.test/nest\" = \"v1.0.0\"\n",
        main,
    );

    let synced = lis(&project, &["sync"]);
    assert!(synced.status.success(), "{}", combined(&synced));
    assert_eq!(go_dependencies(&project), NESTED_DEPENDENCIES);

    let again = lis(&project, &["sync"]);
    let output = combined(&again);
    assert!(again.status.success(), "{output}");
    assert!(output.contains("already in sync"), "{output}");
}

#[test]
fn sync_removes_the_unused_parent_of_a_promoted_nested_module() {
    if !go_and_bindgen_available() {
        return;
    }
    let main = "import _ \"go:lisette.test/nest/inner\"\n\nfn main() {}\n";
    let (_dir, project) = scaffold(
        "\n[dependencies.go]\n\"lisette.test/nest\" = \"v1.0.0\"\n\"lisette.test/nest/inner\" = { version = \"v1.0.0\", via = [\"lisette.test/gone\"] }\n",
        main,
    );

    let synced = lis(&project, &["sync"]);
    assert!(synced.status.success(), "{}", combined(&synced));
    assert_eq!(
        go_dependencies(&project),
        "[dependencies.go]
\"lisette.test/nest/inner\" = \"v1.0.0\"
"
    );
}

#[test]
fn sync_reports_a_version_that_a_local_module_raises() {
    if !go_and_bindgen_available() {
        return;
    }
    let main =
        "import _ \"go:lisette.test/locala\"\nimport _ \"go:lisette.test/leaf\"\n\nfn main() {}\n";
    let (dir, project) = scaffold(
        "\n[dependencies.go]\n\"lisette.test/leaf\" = \"v1.0.0\"\n\"lisette.test/locala\" = { path = \"../a\" }\n",
        main,
    );
    let files: &[(&str, &str)] = &[
        (
            "a/go.mod",
            "module lisette.test/locala\n\ngo 1.21\n\nrequire lisette.test/leaf v1.1.0\n",
        ),
        (
            "a/a.go",
            "package locala\n\nimport \"lisette.test/leaf\"\n\nfunc Hello() string { return leaf.Name() }\n",
        ),
    ];
    for (name, content) in files {
        let path = dir.path().join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    let synced = lis(&project, &["sync"]);
    let output = combined(&synced);
    assert!(synced.status.success(), "{output}");
    assert!(
        output.contains("↑ Upgraded lisette.test/leaf v1.0.0 → v1.1.0"),
        "{output}"
    );
    assert!(
        go_dependencies(&project).contains("\"lisette.test/leaf\" = \"v1.1.0\""),
        "{}",
        go_dependencies(&project)
    );
}

#[test]
fn sync_names_every_unresolved_import_next_to_a_local_module_hint() {
    if !go_and_bindgen_available() {
        return;
    }
    let main = "import _ \"go:lisette.test/locala\"\nimport _ \"go:lisette.test/localb/foo\"\nimport _ \"go:lisette.test/nope\"\n\nfn main() {}\n";
    let (dir, project) = scaffold(
        "\n[dependencies.go]\n\"lisette.test/locala\" = { path = \"../a\" }\n",
        main,
    );
    let files: &[(&str, &str)] = &[
        ("b/go.mod", "module lisette.test/localb\n\ngo 1.21\n"),
        (
            "b/foo/foo.go",
            "package foo\n\ntype Value struct{ N int }\n",
        ),
        (
            "a/go.mod",
            "module lisette.test/locala\n\ngo 1.21\n\nreplace lisette.test/localb => ../b\n",
        ),
        (
            "a/a.go",
            "package locala\n\nfunc Hello() string { return \"hi\" }\n",
        ),
    ];
    for (name, content) in files {
        let path = dir.path().join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    let synced = lis(&project, &["sync"]);
    let output = combined(&synced);
    assert!(!synced.status.success(), "{output}");
    assert!(
        output.contains("is not declared in `lisette.toml`. Run `lis add --path"),
        "{output}"
    );
    assert!(output.contains("`lisette.test/localb/foo`: "), "{output}");
    assert!(output.contains("`lisette.test/nope`"), "{output}");
    assert_eq!(output.matches(" · reason: ").count(), 2, "{output}");
}

#[test]
fn sync_declares_again_until_the_go_graph_stops_changing() {
    if !go_and_bindgen_available() {
        return;
    }
    let (_dir, project) = scaffold(
        "\n[dependencies.go]\n\"lisette.test/looproot\" = \"v1.0.0\"\n\"lisette.test/loopunused\" = \"v1.0.0\"\n",
        "import _ \"go:lisette.test/looproot\"\n\nfn main() {}\n",
    );

    let synced = lis(&project, &["sync"]);
    let output = combined(&synced);
    assert!(synced.status.success(), "{output}");
    assert!(
        output.contains("+ Added lisette.test/loopshared"),
        "{output}"
    );
    assert!(!output.contains("Upgraded"), "{output}");
    assert_eq!(
        go_dependencies(&project),
        "[dependencies.go]
\"lisette.test/looproot\" = \"v1.0.0\"
\"lisette.test/loopshared\" = { version = \"v1.1.0\", via = [\"lisette.test/looproot\"] }
\"lisette.test/looptransitive\" = { version = \"v1.0.0\", via = [\"lisette.test/looproot\"] }
"
    );
}

#[test]
fn sync_promotes_a_nested_module_next_to_its_parent() {
    if !go_and_bindgen_available() {
        return;
    }
    let main = "import _ \"go:lisette.test/nest\"\nimport _ \"go:lisette.test/nest/inner\"\n\nfn main() {}\n";
    let (_dir, project) = scaffold(
        "\n[dependencies.go]\n\"lisette.test/leaf\" = \"v1.0.0\"\n\"lisette.test/nest\" = { version = \"v1.0.0\", via = [\"lisette.test/leaf\"] }\n",
        main,
    );

    let synced = lis(&project, &["sync"]);
    assert!(synced.status.success(), "{}", combined(&synced));
    assert_eq!(go_dependencies(&project), NESTED_DEPENDENCIES);
}

#[test]
fn bindgen_reports_an_unavailable_toolchain_as_its_go_error() {
    if !go_and_bindgen_available() {
        return;
    }
    let (_dir, project) = scaffold("", MAIN);

    let output = lis_with_env(
        &project,
        &["bindgen", "lisette.test/root"],
        &[("GOTOOLCHAIN", "go1.99.0")],
    );
    let text = combined(&output);
    assert!(!output.status.success(), "{text}");
    assert!(text.contains("toolchain not available"), "{text}");
    assert!(!text.contains("Go is not installed"), "{text}");
}
