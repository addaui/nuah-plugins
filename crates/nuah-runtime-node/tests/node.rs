// SPDX-License-Identifier: Apache-2.0
//! Names of packages, and what npm 11.21 really printed (taken from a room on 29 December 2026).
use nuah_runtime_node::{named, clean, read};
use serde_json::json;

#[test]
fn order_and_spelling_do_not_matter() {
    let c = |p: &[&str]| clean(&p.iter().map(|s| s.to_string()).collect::<Vec<_>>()).unwrap();
    assert_eq!(c(&["zod", "lodash"]), c(&["lodash@*", " zod ", "zod"]));
    assert_eq!(c(&["zod@^4", "@types/node@24.x", "a@>=1 <2", "b@latest"]), ["@types/node@24.x", "a@>=1 <2", "b@latest", "zod@^4"]);
}

#[test]
fn links_git_and_files_are_invalid_as_packages() {
    for bad in ["git+https://github.com/a/b.git", "a/b", "github:a/b", "./x", "../x", "/etc", "file:x", "https://example.com/x.tgz", "x@npm:y", "x@https://example.com/y", "x@file:..", "x@a/b", "x.tgz", "x.tar.gz", "--registry=x", "-g", "", "@a", "@a/", "A", "a\nb", "x@", "$(id)"] {
        assert_eq!(clean(&[bad.to_string()]).unwrap_err(), bad);
    }
}

#[test]
fn versions_or_the_package_that_was_the_problem() {
    let lock = r#"{"lockfileVersion":3,"packages":{"":{"dependencies":{"zod":"*"}},"node_modules/zod":{"version":"4.6.7"},"node_modules/a/node_modules/@b/c":{"version":"1.0.0"},"node_modules/@b/c":{"version":"2.0.0"}}}"#;
    assert_eq!(read(true, "", Some(lock)), json!({"versions": {"@b/c": "2.0.0", "zod": "4.6.7"}}));
    let e = "npm error code E404\nnpm error 404 Not Found - GET https://registry.npmjs.org/nosuchpackage-zzqx1 - Not found\nnpm error 404\nnpm error 404  The requested resource 'nosuchpackage-zzqx1@*' could not be found or you do not have permission to access it.\n";
    assert_eq!(read(false, e, None), json!({"problem": {"kind": "not_found", "package": "nosuchpackage-zzqx1"}}));
    let e = "npm error code ENOVERSIONS\nnpm error No versions available for fresh\n";
    assert_eq!(read(false, e, None), json!({"problem": {"kind": "too_new", "package": "fresh"}}));
    let e = "npm error code ERESOLVE\nnpm error ERESOLVE unable to resolve dependency tree\nnpm error\nnpm error While resolving: undefined@undefined\nnpm error Found: react@18.3.1\nnpm error node_modules/react\nnpm error   react@\"18\" from the root project\nnpm error\nnpm error Could not resolve dependency:\nnpm error peer react@\"17.0.2\" from react-dom@17.0.2\nnpm error node_modules/react-dom\n";
    assert_eq!(read(false, e, None), json!({"problem": {"kind": "conflict", "package": "react-dom", "with": "react"}}));
    assert_eq!(read(false, "npm error code E500\n", None), json!({"problem": {"kind": "failed"}}));
    assert_eq!(read(true, "", Some("{")), json!({"problem": {"kind": "failed"}}));
}

#[test]
fn packages_may_be_named_in_the_code() {
    let code = "// my program\n// /// script\n// packages = [\n//   \"one\",\n//   \"two\",\n// ]\n// ///\nx = 1\n";
    assert_eq!(named(code).unwrap(), ["one", "two"]);
    assert_eq!(named("x = 1").unwrap(), [""; 0]);
    // never closed: only words
    assert_eq!(named("// /// script\n// packages = [\"one\"]\nx = 1").unwrap(), [""; 0]);
    assert!(named("// /// script\n// packages = one\n// ///\n").is_err());
    assert!(named("// /// script\n// packages = [1]\n// ///\n").is_err());
}
