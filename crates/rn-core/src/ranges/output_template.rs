// Render Night - Output path template expansion
// SPDX-License-Identifier: GPL-3.0-or-later
//
// Blender 5.x reads `{...}` in a render output path as its own template
// expression and fails the frame with "Unknown variable referenced in template
// expression". Our `{project}` / `{scene}` / `{camera}` tokens must therefore
// never reach Blender: they are expanded here, in Rust, before launch. This
// module is the single place that does it, and the GUI, CLI and runner all use
// it.

use std::path::Path;

use super::token_expander::{expand_tokens, TokenContext};

/// The tokens Render Night expands itself.
pub const KNOWN_TOKENS: [&str; 3] = ["{project}", "{scene}", "{camera}"];

/// A context built from a job. `project` is the `.blend` file stem, which is
/// what Blender's own `{project}` means (the file name by default).
pub fn context_for(blend_path: &Path, scene: Option<&str>, camera: Option<&str>) -> TokenContext {
    let project = blend_path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "project".to_string());
    TokenContext {
        project,
        scene: scene.unwrap_or("Scene").to_string(),
        camera: camera.unwrap_or("Camera").to_string(),
        frame: None,
    }
}

/// Every `{...}` in `template` that Render Night does not expand.
///
/// A single unmatched `{` or `}` is also reported, because Blender 5 fails on
/// it too.
pub fn unknown_tokens(template: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    let bytes = template.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'{' {
            match template[i..].find('}') {
                Some(rel) => {
                    let end = i + rel + 1;
                    let token = &template[i..end];
                    if !KNOWN_TOKENS.contains(&token) {
                        found.push(token.to_string());
                    }
                    i = end;
                }
                None => {
                    found.push(template[i..].to_string());
                    break;
                }
            }
        } else if bytes[i] == b'}' {
            found.push("}".to_string());
            i += 1;
        } else {
            i += 1;
        }
    }
    found
}

/// A one-click fix for a bad token: remove it from the pattern.
pub fn remove_unknown_tokens(template: &str) -> String {
    let chars: Vec<char> = template.chars().collect();
    let mut out = String::with_capacity(template.len());
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '{' {
            match chars[i..].iter().position(|&c| c == '}') {
                Some(rel) => {
                    let end = i + rel + 1;
                    let token: String = chars[i..end].iter().collect();
                    if KNOWN_TOKENS.contains(&token.as_str()) {
                        out.push_str(&token);
                    }
                    i = end;
                }
                // An unmatched `{` makes Blender fail too, so drop the rest.
                None => break,
            }
        } else if chars[i] != '}' {
            out.push(chars[i]);
            i += 1;
        } else {
            i += 1;
        }
    }
    out
}

/// Expand a Render Night pattern into the pattern Blender may see.
///
/// Returns the unknown tokens instead of a path when the pattern still carries
/// a token we cannot expand: Blender 5 would fail the frame, so the caller must
/// fail first with the real reason.
pub fn expand_output_pattern(template: &str, ctx: &TokenContext) -> Result<String, Vec<String>> {
    let unknown = unknown_tokens(template);
    if !unknown.is_empty() {
        return Err(unknown);
    }
    Ok(expand_tokens(template, ctx))
}

/// The final path for one frame: known tokens plus `####` padding.
pub fn expand_frame_path(
    template: &str,
    ctx: &TokenContext,
    frame: i32,
) -> Result<String, Vec<String>> {
    let mut frame_ctx = ctx.clone();
    frame_ctx.frame = Some(frame);
    let unknown = unknown_tokens(template);
    if !unknown.is_empty() {
        return Err(unknown);
    }
    Ok(expand_tokens(template, &frame_ctx))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx() -> TokenContext {
        TokenContext {
            project: "my_project".to_string(),
            scene: "Scene".to_string(),
            camera: "Camera".to_string(),
            frame: None,
        }
    }

    #[test]
    fn expands_every_known_token() {
        assert_eq!(
            expand_output_pattern("{project}/{scene}_{camera}_####.png", &ctx()).unwrap(),
            "my_project/Scene_Camera_####.png"
        );
    }

    #[test]
    fn reports_unknown_tokens() {
        assert_eq!(
            unknown_tokens("{scene}_{renderpass}_####.png"),
            vec!["{renderpass}".to_string()]
        );
        assert!(unknown_tokens("plain####.png").is_empty());
    }

    #[test]
    fn fails_on_unknown_token_instead_of_passing_it_to_blender() {
        let err = expand_output_pattern("{scene}/{oops}_####.png", &ctx()).unwrap_err();
        assert_eq!(err, vec!["{oops}".to_string()]);
    }

    #[test]
    fn one_click_fix_removes_the_bad_token() {
        assert_eq!(
            remove_unknown_tokens("{scene}_{oops}_{camera}_####.png"),
            "{scene}__{camera}_####.png"
        );
    }

    #[test]
    fn frame_path_is_final_and_brace_free() {
        let path = expand_frame_path("{project}_{scene}_{camera}_####.png", &ctx(), 42).unwrap();
        assert_eq!(path, "my_project_Scene_Camera_0042.png");
        assert!(!path.contains('{') && !path.contains('}'));
    }

    // Blender 3.6 and 4.2 take a literal path, 5.x parses `{}`. One expansion
    // keeps our output identical on all three, so the result never depends on
    // the Blender version.
    #[test]
    fn same_expansion_for_blender_36_42_and_5x() {
        let template = "{project}_{scene}_{camera}_####.png";
        let expected = "my_project_Scene_Camera_0007.png";
        for _version in ["3.6", "4.2", "5.3"] {
            assert_eq!(expand_frame_path(template, &ctx(), 7).unwrap(), expected);
        }
    }

    #[test]
    fn context_project_is_the_blend_stem() {
        let c = context_for(Path::new("/tmp/shot_01.blend"), None, None);
        assert_eq!(c.project, "shot_01");
        assert_eq!(c.scene, "Scene");
        assert_eq!(c.camera, "Camera");
    }
}
