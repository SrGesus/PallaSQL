//! SQL REPL Binary
//!
//! Implement a SQL Read-Eval-Print Loop (REPL) that provides an
//! interactive interface for executing SQL DDL and DQL statements.

use std::env::args;
use std::io::{self, IsTerminal, Stdout};
use std::time::Duration;
use std::{error::Error, time::Instant};

use crossterm::style::Stylize;

use pallasql::parser::Parser;
use pallasql::semana::SemanticAnalysis;
use pallasql::storage::Database;

/// Main entry point for the SQL REPL.
///
/// Creates a database instance and enters an interactive loop where users
/// can enter SQL statements. Each statement is parsed, analyzed, prepared,
/// and executed in sequence.
pub fn main() -> Result<(), Box<dyn Error>> {
    // dbg!(include_bytes!(concat!(env!("OUT_DIR"), "/core/release/libpallasql_core.rlib")));

    // Initialize the database instance
    let mut db = Database::default();

    // Set up standard I/O for the REPL
    let stdin = io::stdin();
    let mut stdout = io::stdout();

    // Usage
    if args().len() > 1 {
        eprintln!("A REPL for pallasql26 MMDB.\n");
        eprintln!("Usage: sql");
        return Ok(());
    }

    if stdin.is_terminal() {
        // Fancy read line if user is using normal stdin
        let history = Box::new(
            FileBackedHistory::with_file(50, ".pallasql26_history".into())
                .expect("Error configuring history with file"),
        );

        let mut line_editor = Reedline::create()
            .with_validator(Box::new(StatementTerminator))
            .with_history(history)
            .use_bracketed_paste(true);
        let prompt = PallasqlPrompt;

        // 1. Read line from stdin
        // 2. Parse SQL using Parser::parse()
        // 3. For each AST statement:
        //    - Analyze with SemanticAnalysis::analyze()
        //    - Call statement.prepare() and statement.execute()
        // 4. Print results or errors to stdout
        // 5. Loop until EOF or exit command
        loop {
            let sig = line_editor.read_line(&prompt);
            match sig {
                Ok(Signal::Success(input)) => {
                    execute(&mut db, &input, &mut stdout);
                }
                Ok(Signal::CtrlC) => continue,
                Ok(Signal::CtrlD) => break,
                x => {
                    println!("Event: {:?}", x);
                }
            }
        }
    } else {
        let mut input = String::new();
        loop {
            let n = stdin.read_line(&mut input)?;

            if n == 0 {
                break;
            }

            if input.trim_end().ends_with(";") {
                execute(&mut db, &input, &mut stdout);

                input.clear();
            }
        }
    }
    Ok(())
}

fn execute(db: &mut Database, input: &str, stdout: &mut Stdout) {
    let ast = match Parser.parse(input) {
        Ok(ast) => ast,
        Err(err) => {
            eprintln!(
                "{}\n{}",
                "Parser Error:".red().bold(),
                err.to_string().red()
            );
            return;
        }
    };

    let mut total = Duration::default();
    let count = ast.statements.len();
    for ast_stmt in ast.statements {
        let now = Instant::now();
        let mut stmt = match SemanticAnalysis::new(db).analyze(ast_stmt) {
            Ok(ast) => ast,
            Err(err) => {
                eprintln!(
                    "{}\n{}",
                    "Semantic Error:".red().bold(),
                    err.to_string().red()
                );
                return;
            }
        };
        println!("Analyzed query in {}ms", now.elapsed().as_millis());

        let now = Instant::now();
        if let Err(err) = stmt.prepare(db) {
            eprintln!(
                "{}\n{}",
                "Prepare Error:".red().bold(),
                err.to_string().red()
            );
            return;
        }
        println!("Prepared query in {}ms", now.elapsed().as_millis());

        let now = Instant::now();
        if let Err(err) = stmt.execute(db, stdout) {
            eprintln!(
                "{}\n{}",
                "Execute Error:".red().bold(),
                err.to_string().red()
            );
            return;
        }
        let elapsed = now.elapsed();
        total += elapsed;
        println!("Executed query in {}ms", elapsed.as_millis());
    }
    if count > 1 {
        println!(
            "Total execution time for {} queries: {}ms",
            count,
            total.as_millis()
        );
    }
}

use reedline::{
    FileBackedHistory, Prompt, PromptHistorySearchStatus, Reedline, Signal, ValidationResult,
    Validator,
};

/// Just a validator for reedline, ends prompt when line ends in ;
struct StatementTerminator;

impl Validator for StatementTerminator {
    fn validate(&self, stmts: &str) -> ValidationResult {
        if stmts.is_empty() || stmts.trim_end().ends_with(";") {
            ValidationResult::Complete
        } else {
            ValidationResult::Incomplete
        }
    }
}

/// Our cool but simple prompt
struct PallasqlPrompt;

impl Prompt for PallasqlPrompt {
    fn render_prompt_left(&self) -> std::borrow::Cow<'_, str> {
        "pallasql".into()
    }

    fn render_prompt_right(&self) -> std::borrow::Cow<'_, str> {
        "".into()
    }

    fn render_prompt_indicator(
        &self,
        _prompt_mode: reedline::PromptEditMode,
    ) -> std::borrow::Cow<'_, str> {
        "> ".into()
    }

    fn render_prompt_multiline_indicator(&self) -> std::borrow::Cow<'_, str> {
        "     :|  ".into()
    }

    fn render_prompt_history_search_indicator(
        &self,
        history_search: reedline::PromptHistorySearch,
    ) -> std::borrow::Cow<'_, str> {
        let prefix = match history_search.status {
            PromptHistorySearchStatus::Passing => "",
            PromptHistorySearchStatus::Failing => "failing ",
        };

        std::borrow::Cow::Owned(format!(
            "({}reverse-search: {}) ",
            prefix, history_search.term
        ))
    }
}
