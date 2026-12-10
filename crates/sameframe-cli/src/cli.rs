//! Argument definitions (clap derive). No logic here.

use std::path::PathBuf;

use clap::{Args, Parser, Subcommand, ValueEnum};

#[derive(Debug, Parser)]
#[command(
    name = "sameframe",
    version,
    about = "Same scene, same pixels: audit, bisect and reproduce renderer output."
)]
pub(crate) struct Cli {
    #[command(subcommand)]
    pub(crate) command: Command,
}

#[derive(Debug, Subcommand)]
pub(crate) enum Command {
    /// Render a scene with the reference CPU tracer and write per-pass PFMs + digests.
    Render(RenderArgs),
    /// Run an audit plan (TOML) against a renderer and write a hash matrix report.
    Audit(AuditArgs),
    /// Print canonical digests of every pass in an EXR/PFM file.
    Hash(HashArgs),
    /// Localise where two runs first diverge (stage → pass → tile → pixel).
    Bisect(BisectArgs),
    /// Regenerate the hash-matrix report for an existing plan directory.
    Report(ReportArgs),
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub(crate) enum FilmArg {
    Reproducible,
    Fast,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub(crate) enum SamplerArg {
    Independent,
    Sobol,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub(crate) enum PolicyArg {
    BitExact,
    Canonical,
}

#[derive(Debug, Args)]
pub(crate) struct RenderArgs {
    #[arg(long, default_value = "builtin:cornell")]
    pub(crate) scene: String,
    #[arg(long, default_value_t = 256)]
    pub(crate) width: u32,
    #[arg(long, default_value_t = 256)]
    pub(crate) height: u32,
    #[arg(long, default_value_t = 16)]
    pub(crate) spp: u32,
    #[arg(long, default_value_t = 6)]
    pub(crate) max_depth: u32,
    #[arg(long, default_value_t = 0)]
    pub(crate) seed: u64,
    /// 0 = all cores.
    #[arg(long, default_value_t = 0)]
    pub(crate) threads: usize,
    #[arg(long, value_enum, default_value = "reproducible")]
    pub(crate) film: FilmArg,
    /// Where each sample's random numbers come from; Sobol converges faster.
    #[arg(long, value_enum, default_value = "independent")]
    pub(crate) sampler: SamplerArg,
    /// Output directory for `<pass>.pfm` files. Omit to only print digests.
    #[arg(long)]
    pub(crate) out: Option<PathBuf>,
    /// Emit digests as JSON.
    #[arg(long)]
    pub(crate) json: bool,
}

#[derive(Debug, Args)]
pub(crate) struct AuditArgs {
    /// Path to the plan TOML.
    pub(crate) plan: PathBuf,
    /// Print the commands that would run, without rendering.
    #[arg(long)]
    pub(crate) dry_run: bool,
}

#[derive(Debug, Args)]
pub(crate) struct HashArgs {
    pub(crate) file: PathBuf,
    #[arg(long, value_enum, default_value = "canonical")]
    pub(crate) policy: PolicyArg,
}

#[derive(Debug, Args)]
pub(crate) struct BisectArgs {
    /// Run directory A (contains manifest.json).
    pub(crate) run_a: PathBuf,
    /// Run directory B.
    pub(crate) run_b: PathBuf,
    /// Also load pixels of differing root passes and report ULP statistics.
    #[arg(long)]
    pub(crate) pixels: bool,
    /// Write a diff mosaic (PPM) of this pass, e.g. `beauty`.
    #[arg(long, value_name = "PASS")]
    pub(crate) mosaic_pass: Option<String>,
    #[arg(long, default_value = "mosaic.ppm")]
    pub(crate) mosaic_out: PathBuf,
    /// Machine-readable output.
    #[arg(long)]
    pub(crate) json: bool,
}

#[derive(Debug, Args)]
pub(crate) struct ReportArgs {
    /// Plan directory (`<output_dir>/<plan name>`).
    pub(crate) plan_dir: PathBuf,
    /// Write to file instead of stdout.
    #[arg(long)]
    pub(crate) out: Option<PathBuf>,
}
