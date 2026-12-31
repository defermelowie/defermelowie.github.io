use std::{
    env, ffi, fs,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use xshell::{cmd, Shell};

// -------------------------------------------------------------
// Helper function that define various "settings"
// -------------------------------------------------------------

fn source_dir() -> Result<PathBuf> {
    Path::new("site/")
        .canonicalize()
        .context("site source directory does not exist")
}

/// Container image that provides zola
const ZOLA_IMAGE: &str = "ghcr.io/getzola/zola:v0.20.0";

/// Get a list of source directories for all wasm modules
fn wasm_source_dirs() -> Result<Vec<PathBuf>> {
    let entries = Path::new("wasm/")
        .canonicalize()
        .map(|p| p.read_dir())
        .flatten()
        .context("could not read 'wasm' dir")?;
    let subdirs = entries
        .filter_map(|res| res.ok())
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect();
    Ok(subdirs)
}

/// Get path of site's static directory
fn static_dir() -> Result<PathBuf> {
    source_dir().map(|path| path.join("static"))
}

fn build_dir() -> Result<PathBuf> {
    env::current_dir()
        .map(|p| p.join("public"))
        .context("failed to construct path of build directory")
}

// -------------------------------------------------------------
// Command line interface
// -------------------------------------------------------------

#[derive(Parser)]
#[command(version, about)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Fetch the theme
    Setup,
    /// Build the site to `./public`
    Build,
    /// Serve the site locally for development
    Serve,
    /// Build and update wasm modules
    Wasm,
    /// Clean build artifacts
    Clean,
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let sh = Shell::new()?;

    match cli.command {
        Commands::Setup => setup(&sh),
        Commands::Build => build(&sh),
        Commands::Serve => serve(&sh),
        Commands::Wasm => wasm(&sh),
        Commands::Clean => clean(&sh),
    }
}

// -------------------------------------------------------------
// Subcommand implementations
// -------------------------------------------------------------

fn setup(sh: &Shell) -> Result<()> {
    // Init submodules
    cmd!(sh, "git submodule update --init").run()?;

    // Fetch zola
    cmd!(sh, "podman pull {ZOLA_IMAGE}").run()?;

    // Install wasm-pack
    cmd!(sh, "cargo install --locked wasm-pack").run()?;

    // Return success
    Ok(())
}

fn serve(sh: &Shell) -> Result<()> {
    let source_dir = source_dir()?;

    // Serve site on http://127.0.0.1:1111
    // The host network is used since live reload needs a second port, picked by zola.
    // `--force` lets zola rebuild into its output directory inside the container.
    // SELinux labels are disabled to avoid relabeling the mounted files.
    cmd!(
        sh,
        "podman run --rm --init --network host --security-opt label=disable
            --volume {source_dir}:/site:ro --workdir /site
            {ZOLA_IMAGE} serve --force --output-dir /tmp/public"
    )
    .run()?;

    // Return success
    Ok(())
}

fn build(sh: &Shell) -> Result<()> {
    let output_dir = build_dir()?;

    // Remove old builds
    clean(sh)?;

    // First, build the site
    // Mount the parent directory, since zola itself creates the output directory
    let root = output_dir.parent().context("build directory has no parent")?;
    cmd!(
        sh,
        "podman run --rm --network none --security-opt label=disable
            --volume {root}:/blog --workdir /blog/site
            {ZOLA_IMAGE} build --output-dir /blog/public"
    )
    .run()?;

    // Return success
    Ok(())
}

fn wasm(sh: &Shell) -> Result<()> {
    let static_dir = static_dir()?;
    for dir in wasm_source_dirs()? {
        // Build wasm
        sh.change_dir(&dir);
        cmd!(sh, "wasm-pack build --target web --out-dir pkg").run()?;
        // Determine which output files to copy
        let output_dir = dir.join("pkg").canonicalize()?;
        let copy_files = output_dir
            .read_dir()?
            .filter_map(|r| r.ok())
            .map(|e| e.path())
            .filter(|p| p.is_file())
            .filter(|p| {
                let ext = p.extension().and_then(|s| s.to_str());
                match ext {
                    Some("js") => true,
                    Some("wasm") => true,
                    Some(_) => false,
                    None => false,
                }
            })
            .collect::<Vec<PathBuf>>();
        // Copy these output files to the blog's static folder
        for file in copy_files {
            let dest_path = static_dir.join(file.file_name().unwrap());
            fs::copy(&file, &dest_path).context(format!(
                "Failed to copy {} to {}",
                file.display(),
                dest_path.display()
            ))?;
        }
    }
    Ok(())
}

fn clean(_: &Shell) -> Result<()> {
    let output_dir = build_dir()?;

    // Remove output directory
    if output_dir.exists() {
        fs::remove_dir_all(&output_dir)
            .context(format!("could not remove {}", output_dir.display()))?;
    }

    // Return success
    Ok(())
}
