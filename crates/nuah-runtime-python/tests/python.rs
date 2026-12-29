// SPDX-License-Identifier: Apache-2.0
//! Names of packages, and what uv 0.14 really printed (taken from a room on 29 December 2026).
use nuah_runtime_python::{named, clean, read};
use serde_json::json;

#[test]
fn order_and_spelling_do_not_matter() {
    let c = |p: &[&str]| clean(&p.iter().map(|s| s.to_string()).collect::<Vec<_>>()).unwrap();
    assert_eq!(c(&["pandas", "numpy"]), c(&["NumPy", "pandas", "numpy"]));
    assert_eq!(c(&["Foo.Bar__baz [Z, a] >= 1.0 , <2"]), ["foo-bar-baz[a,z]<2,>=1.0"]);
    assert_eq!(c(&["a==1.*", "b~=2.1", "c!=1.0+local"]), ["a==1.*", "b~=2.1", "c!=1.0+local"]);
}

#[test]
fn links_git_and_files_are_invalid_as_packages() {
    for bad in ["git+https://example.com/x", "./x", "../x", "/etc/passwd", "https://example.com/x.whl", "x @ https://example.com/x.whl", "x; python_version>'3'", "-r other.txt", "--index-url", "", " ", "a b", "x==", "x[", "x[]", "a\nb", "-x", "x-", "x==1 --hash=y", "x.whl/y", "$(id)"] {
        let e = clean(&[bad.to_string()]).unwrap_err();
        assert_eq!(e, bad, "the name that is wrong is said");
    }
}

#[test]
fn versions_or_the_package_that_was_the_problem() {
    let lock = "numpy==2.5.5 \\\n    --hash=sha256:aa\n    # via pandas\npandas==3.1.2 \\\n    --hash=sha256:bb\n# done\n";
    assert_eq!(read(true, "", Some(lock)), json!({"versions": {"numpy": "2.5.5", "pandas": "3.1.2"}}));
    let e = "error: No solution found when resolving dependencies\n  cause: Because nosuchpackage-zzqx1 was not found in the package registry and you require nosuchpackage-zzqx1, we can conclude that your requirements are unsatisfiable.\n";
    assert_eq!(read(false, e, None), json!({"problem": {"kind": "not_found", "package": "nosuchpackage-zzqx1"}}));
    let e = "  cause: Because all versions of docopt have no usable wheels and you require docopt, we can conclude that your requirements are unsatisfiable.\n\nhint: Wheels are required for `docopt` because building from source is disabled for all packages (i.e., with `--no-build`)\n";
    assert_eq!(read(false, e, None), json!({"problem": {"kind": "no_ready_build", "package": "docopt"}}));
    let e = "error: No solution found when resolving dependencies\n  cause: Because there are no versions of fresh and you require fresh, we can conclude that your requirements are unsatisfiable.\n\nhint: `fresh` was filtered by `exclude-newer` to only include packages uploaded before 2026-12-25T21:28:05Z.";
    assert_eq!(read(false, e, None), json!({"problem": {"kind": "too_new", "package": "fresh"}}));
    let e = "error: No solution found when resolving dependencies\n  cause: Because there is no version of greet==7 and you require greet==7, we can conclude that your requirements are unsatisfiable.";
    assert_eq!(read(false, e, None), json!({"problem": {"kind": "not_found", "package": "greet"}}));
    for (e, package, with) in [
        ("Because requests==2.31.0 depends on urllib3>=1.21.1,<3 and you require requests==2.31.0, we can conclude that you require urllib3>=1.21.1,<3.\n         And because you require urllib3==1.20, we can conclude", "requests", "urllib3"),
        ("Because all versions of django depend on asgiref>=3.6.0,<4 and you require asgiref<3, we can conclude", "django", "asgiref"),
        ("Because only foo[extra]<=1.0 is available and foo[extra]>=1.0 depends on bar[x]>2 and there are no versions of bar>2, we can conclude", "foo", "bar"),
    ] {
        let e = format!("error: No solution found when resolving dependencies\n  cause: {e} that your requirements are unsatisfiable.");
        assert_eq!(read(false, &e, None), json!({"problem": {"kind": "conflict", "package": package, "with": with}}));
    }
    assert_eq!(read(false, "something else\n", None), json!({"problem": {"kind": "failed"}}));
    // it says it went well and left no list
    assert_eq!(read(true, "", None), json!({"problem": {"kind": "failed"}}));
}

#[test]
fn packages_may_be_named_in_the_code() {
    let code = "# my program\n# /// script\n# dependencies = [\n#   \"one\",\n#   \"two\",\n# ]\n# ///\nx = 1\n";
    assert_eq!(named(code).unwrap(), ["one", "two"]);
    assert_eq!(named("x = 1").unwrap(), [""; 0]);
    // never closed: only words
    assert_eq!(named("# /// script\n# dependencies = [\"one\"]\nx = 1").unwrap(), [""; 0]);
    assert!(named("# /// script\n# dependencies = one\n# ///\n").is_err());
    assert!(named("# /// script\n# dependencies = [1]\n# ///\n").is_err());
}
