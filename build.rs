use std::process::Command;

use cfgrammar::yacc::YaccKind;
use lrlex::CTLexerBuilder;

fn main() {
    // lexer and parser
    CTLexerBuilder::new()
        .lrpar_config(|ctp| {
            ctp.yacckind(YaccKind::Grmtools)
                .grammar_in_src_dir("parser/sql.y")
                .unwrap()
        })
        .lexer_in_src_dir("parser/sql.l")
        .unwrap()
        .case_insensitive(true)
        .build()
        .unwrap();

    // // Make sure core is compiled into the .rlib file
    // let target_dir = format!("{}/core", std::env::var("OUT_DIR").unwrap());
    // let status = Command::new("cargo")
    //     .args([
    //         "build",
    //         "--release",
    //         "-p",
    //         "imlab-core",
    //         "--target-dir",
    //         &target_dir,
    //     ])
    //     .status()
    //     .unwrap_or_else(|e| panic!("failed to spawn `cargo build -p imlab-core`: {e}"));
    // if !status.success() {
    //     panic!("`cargo build -p imlab-core` failed with {status}");
    // }
}
