use sorocrypt_core as vault;
use std::{collections::BTreeMap, env, path::Path, process::ExitCode};
use zeroize::Zeroizing;

type Messages = BTreeMap<String, String>;

fn usage(t: &Messages) {
    println!(
        "SoroCrypt 0.2.0-alpha\n{}\n{}: sorocrypt [--lang CODE]",
        t["warning"], t["help"]
    );
    for (op, args) in [
        ("create", "VAULT [single|chunked]"),
        ("list", "VAULT"),
        ("import", "VAULT SOURCE"),
        ("export", "VAULT DEST"),
        ("convert", "VAULT DEST single|chunked"),
        ("verify", "VAULT"),
        ("change-password", "VAULT"),
    ] {
        println!("  {op} {args:<28} {}", t[op]);
    }
}

fn run(t: &Messages, args: &[String]) -> Result<(), ()> {
    let a: Vec<_> = args.iter().map(String::as_str).collect();
    let chunked = match a.as_slice() {
        ["create", _, layout] | ["convert", _, _, layout]
            if matches!(*layout, "single" | "chunked") =>
        {
            *layout == "chunked"
        }
        ["create" | "list" | "verify" | "change-password", _] | ["import" | "export", _, _] => {
            false
        }
        _ => {
            usage(t);
            return Err(());
        }
    };
    let ask = |key: &str| {
        rpassword::prompt_password(format!("{}: ", t[key]))
            .map(Zeroizing::new)
            .map_err(|_| ())
    };
    let op = a[0];
    let path = Path::new(a[1]);
    let pw = if op == "create" {
        Zeroizing::new(String::new())
    } else {
        ask("password")?
    };
    let new = if matches!(op, "create" | "change-password") {
        let new = ask("newPassword")?;
        if new.chars().count() < 12 || new != ask("repeat")? {
            eprintln!("{}", t["mismatch"]);
            return Err(());
        }
        new
    } else {
        Zeroizing::new(String::new())
    };
    match op {
        "create" => vault::create(path, &new, chunked),
        "list" => vault::list(path, &pw).map(|files| {
            for file in files {
                println!(
                    "{}\t{}{}",
                    file.size,
                    file.path,
                    if file.directory { "/" } else { "" }
                );
            }
        }),
        "import" => vault::import(path, &pw, Path::new(a[2])),
        "export" => vault::export(path, &pw, Path::new(a[2])),
        "verify" => vault::verify(path, &pw),
        "convert" => vault::convert(path, &pw, Path::new(a[2]), chunked),
        _ => vault::change_password(path, &pw, &new),
    }
    .map_err(|_| ())
}

fn main() -> ExitCode {
    let locales: BTreeMap<String, Messages> =
        serde_json::from_str(include_str!(concat!(env!("OUT_DIR"), "/locales.json"))).unwrap();
    let mut args: Vec<_> = env::args().skip(1).collect();
    let language = if args.len() >= 2 && args[0] == "--lang" {
        args.drain(..2).next_back().unwrap()
    } else {
        ["LC_ALL", "LC_MESSAGES", "LANG"]
            .iter()
            .filter_map(|k| env::var(k).ok())
            .find(|s| !s.is_empty())
            .unwrap_or_default()
    };
    let code = language
        .split(['.', '_', '-'])
        .next()
        .unwrap_or("")
        .to_lowercase();
    let t = locales.get(&code).unwrap_or(&locales["en"]);
    if args.is_empty() || args[0] == "--help" {
        usage(t);
        return ExitCode::SUCCESS;
    }
    if run(t, &args).is_err() {
        eprintln!("{}", t["error"]);
        return ExitCode::FAILURE;
    }
    if args[0] != "list" {
        println!("{}", t["done"]);
    }
    ExitCode::SUCCESS
}
