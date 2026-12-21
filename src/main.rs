fn main() -> std::io::Result<()> {
    let mut args = std::env::args_os().skip(1);
    let mode = args.next();
    let mode = mode.as_deref().and_then(|s| s.to_str()).unwrap_or("");
    if !rustspace_core::command(mode, args)? {
        println!(
            "RustSpace CLI · [--lang zh|en]\n  rustspace --stream [DIR…]\n  rustspace --scan [DIR…]\n  rustspace --plan [DIR…]\n  rustspace --auto\n  rustspace --json scan|plan DIR [OFFSET]\n  rustspace --json clean DIR ID --confirm\n  rustspace --json files PROJECT [KIND] [OFFSET|all] [QUERY]\n  rustspace --json delete-file PROJECT PATH FILE_ID --confirm\n  rustspace --mcp DIR [--allow-clean] [--allow-delete-file]\n  rustspace --version"
        );
        if !matches!(mode, "" | "--help" | "-h") {
            std::process::exit(2);
        }
    }
    Ok(())
}
