// Render Night CLI - Entry Point
// SPDX-License-Identifier: GPL-3.0-or-later

mod args;
mod runner;
mod terminal;

use clap::Parser;
use std::path::Path;
use std::process::ExitCode;

use args::{Cli, Commands};
use rn_core::blender::{
    discover_all_blenders, inspect_blend, resolve_blender_for_cli, InspectOptions, Platform,
    RealBlenderFs, RealBlenderProber, RealEnv,
};
use runner::{run_cli_queue, CliRunOptions};

fn rn_grade_export_format(name: &str) -> Option<rn_grade::ExportFormat> {
    rn_grade::ExportFormat::from_name(name)
}

#[tokio::main]
async fn main() -> ExitCode {
    let cli = Cli::parse();

    if cli.smoke_test {
        let current_exe = std::env::current_exe().expect("Failed to get current executable path");
        let parent_dir = current_exe
            .parent()
            .expect("Failed to get parent directory");
        let gui_bin_name = format!("render-night-gui{}", std::env::consts::EXE_SUFFIX);
        let gui_path = parent_dir.join(&gui_bin_name);
        if !gui_path.exists() {
            eprintln!("Error: GUI binary not found at {}", gui_path.display());
            return ExitCode::from(1);
        }
        let status = std::process::Command::new(&gui_path)
            .arg("--smoke-test")
            .status()
            .expect("Failed to execute render-night-gui --smoke-test");
        return if status.success() {
            ExitCode::from(0)
        } else {
            ExitCode::from(status.code().unwrap_or(1) as u8)
        };
    }

    if cli.doctor {
        let report = rn_core::diagnostics::run_diagnostics(None);
        println!("{}", report.to_markdown());
        return ExitCode::from(0);
    }

    // 1. Check Subcommands
    if let Some(cmd) = cli.command {
        match cmd {
            Commands::Doctor { target_dir } => {
                let target_path = target_dir.as_ref().map(Path::new);
                let report = rn_core::diagnostics::run_diagnostics(target_path);
                println!("{}", report.to_markdown());
                ExitCode::from(0)
            }
            Commands::View { path } => {
                let target = Path::new(&path);
                if !target.exists() {
                    eprintln!("Error: path not found: {}", target.display());
                    return ExitCode::from(2);
                }
                let current_exe =
                    std::env::current_exe().expect("Failed to get current executable path");
                let parent_dir = current_exe
                    .parent()
                    .expect("Failed to get parent directory");
                let gui_path =
                    parent_dir.join(format!("render-night-gui{}", std::env::consts::EXE_SUFFIX));
                if !gui_path.exists() {
                    eprintln!("Error: GUI binary not found at {}", gui_path.display());
                    return ExitCode::from(1);
                }
                let status = std::process::Command::new(&gui_path).arg(target).status();
                match status {
                    Ok(s) if s.success() => ExitCode::from(0),
                    Ok(s) => ExitCode::from(s.code().unwrap_or(1) as u8),
                    Err(e) => {
                        eprintln!("Error: could not launch {}: {e}", gui_path.display());
                        ExitCode::from(1)
                    }
                }
            }
            Commands::Grade {
                input_dir,
                settings,
                preset,
                out,
                format,
                jpeg_quality,
                device,
                video,
                video_preset,
                video_quality,
                fps,
            } => {
                let input = Path::new(&input_dir);
                if !input.is_dir() {
                    eprintln!("Error: input folder not found: {}", input.display());
                    return ExitCode::from(2);
                }
                let format_kind = match rn_grade_export_format(&format) {
                    Some(f) => f,
                    None => {
                        eprintln!("Error: unknown format {format:?} (use png, png16, jpeg, tiff, tiff16, exr)");
                        return ExitCode::from(2);
                    }
                };
                let grade = match rn_core::grade::load_grade_settings(
                    input,
                    &settings,
                    preset.as_deref(),
                ) {
                    Ok(g) => g,
                    Err(e) => {
                        eprintln!("Error: {e}");
                        return ExitCode::from(1);
                    }
                };
                let out_dir = match out {
                    Some(dir) => std::path::PathBuf::from(dir),
                    None => rn_core::grade::default_grade_output_dir(input),
                };
                let also_video = video.is_some() || video_preset.is_some();
                let selected_preset = match video_preset.as_deref() {
                    Some(name) => match rn_core::schemas::convert::ConvertPreset::from_id(name) {
                        Some(p) => p,
                        None => {
                            eprintln!("Error: unknown video preset {name:?}");
                            return ExitCode::from(2);
                        }
                    },
                    None => rn_core::schemas::convert::ConvertPreset::Mp4H264,
                };
                let _ = video;
                let run_cfg = rn_core::grade::GradeRunConfig {
                    jpeg_quality,
                    device: match device.trim().to_ascii_lowercase().as_str() {
                        "gpu" => rn_grade::DevicePreference::Gpu,
                        "cpu" => rn_grade::DevicePreference::Cpu,
                        _ => rn_grade::DevicePreference::Auto,
                    },
                    also_video,
                    video_preset: selected_preset,
                    video_quality,
                    fps,
                };
                let cancel = rn_core::convert::CancelToken::new();
                let mut last_percent = -1i32;
                let result = rn_core::grade::run_grade_folder(
                    input,
                    &grade,
                    &out_dir,
                    format_kind,
                    &run_cfg,
                    &cancel,
                    None,
                    |p| {
                        let percent = p.percent.floor() as i32;
                        if percent != last_percent {
                            last_percent = percent;
                            println!(
                                "grade: {}/{} frames ({:.0}%){}",
                                p.frames_done,
                                p.frames_total,
                                p.percent,
                                p.eta_seconds
                                    .map(|e| format!(" eta {e}s"))
                                    .unwrap_or_default()
                            );
                        }
                    },
                );
                match result {
                    Ok(rn_core::grade::GradeRunOutcome::Completed {
                        frames_done,
                        video_path,
                    }) => {
                        println!(
                            "Graded {} frame(s) to {}{}",
                            frames_done,
                            out_dir.display(),
                            video_path.map(|v| format!(" + {v}")).unwrap_or_default()
                        );
                        ExitCode::from(0)
                    }
                    Ok(rn_core::grade::GradeRunOutcome::Canceled { .. }) => {
                        eprintln!("Grade export canceled");
                        ExitCode::from(1)
                    }
                    Err(e) => {
                        eprintln!("Error: {e}");
                        ExitCode::from(1)
                    }
                }
            }
            Commands::ListBlenders => {
                let blenders = discover_all_blenders(&[]);
                if blenders.is_empty() {
                    println!("No Blender installations found on system.");
                } else {
                    println!("Discovered {} Blender installation(s):", blenders.len());
                    for b in blenders {
                        println!(
                            "- Blender {} ({:?}): {}",
                            b.version, b.source, b.display_path
                        );
                    }
                }
                ExitCode::from(0)
            }
            Commands::Inspect {
                blend_path,
                blender,
            } => {
                let path = Path::new(&blend_path);
                if !path.exists() {
                    eprintln!("Error: File not found: {}", blend_path);
                    return ExitCode::from(2);
                }
                let canonical_path = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());

                let resolved = match resolve_blender_for_cli(
                    blender.as_deref(),
                    &[],
                    &RealBlenderFs,
                    &RealBlenderProber::default(),
                    &RealEnv,
                    Platform::current(),
                ) {
                    Ok(b) => b,
                    Err(e) => {
                        eprintln!("Blender resolution failed: {}", e);
                        return ExitCode::from(2);
                    }
                };

                let opts = InspectOptions::default();
                match inspect_blend(&canonical_path, &resolved.executable, &opts).await {
                    Ok(output) => {
                        match serde_json::to_string_pretty(&output) {
                            Ok(json) => println!("{}", json),
                            Err(e) => {
                                eprintln!("JSON serialization error: {}", e);
                                return ExitCode::from(1);
                            }
                        }
                        ExitCode::from(0)
                    }
                    Err(e) => {
                        eprintln!("Inspection error: {}", e);
                        ExitCode::from(1)
                    }
                }
            }
        }
    } else if let Some(queue_file) = cli.queue {
        let res = run_cli_queue(CliRunOptions {
            queue_file,
            blender: cli.blender,
            post_action: cli.post_action,
            resume: cli.resume,
            preset: cli.preset,
            dry_run: cli.dry_run,
            strict: cli.strict,
            fail_on_warning: cli.fail_on_warning,
            runner_script_path: cli.runner_script_path,
            base_dir: cli.base_dir,
            skip_countdown: cli.skip_countdown,
        })
        .await;
        ExitCode::from(res.exit_code as u8)
    } else {
        eprintln!("Error: Missing file path for --queue option or subcommand.");
        eprintln!("Run \"render-night --help\" for usage information.");
        ExitCode::from(2)
    }
}
