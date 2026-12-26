use std::path::Path;

use anyhow::Result;
use assert_cmd::cargo;
use assert_fs::prelude::*;
use predicates::prelude::*;

#[test]
fn help() -> Result<()> {
    let mut cmd = cargo::cargo_bin_cmd!();
    let assert = cmd.arg("--help").assert();

    assert
        .success()
        .stderr(predicate::str::is_empty())
        .stdout(predicate::str::contains(
            "hevc_hdr_editor [OPTIONS] --config <CONFIG> [input_pos]",
        ));
    Ok(())
}

#[test]
fn version() -> Result<()> {
    let mut cmd = cargo::cargo_bin_cmd!();
    let assert = cmd.arg("--version").assert();

    assert.success().stderr(predicate::str::is_empty());

    Ok(())
}

#[test]
fn edit() -> Result<()> {
    let temp = assert_fs::TempDir::new().unwrap();

    let input_file = Path::new("assets/regular.hevc");
    let edit_config = Path::new("assets/example_config.json");

    let output_file = temp.child("output.hevc");
    let expected_file = Path::new("assets/regular_example_cfg.hevc");

    let assert = cargo::cargo_bin_cmd!()
        .arg("--input")
        .arg(input_file)
        .arg("--config")
        .arg(edit_config)
        .arg("--output")
        .arg(output_file.as_ref())
        .assert();

    assert.success().stderr(predicate::str::is_empty());

    output_file
        .assert(predicate::path::is_file())
        .assert(predicate::path::eq_file(expected_file));

    Ok(())
}

#[test]
fn edit_mkv() -> Result<()> {
    let temp = assert_fs::TempDir::new().unwrap();

    let input_file = Path::new("assets/regular.mkv");
    let edit_config = Path::new("assets/example_config.json");

    let output_file = temp.child("output.hevc");
    let expected_file = Path::new("assets/regular_example_cfg.hevc");

    let assert = cargo::cargo_bin_cmd!()
        .arg("--input")
        .arg(input_file)
        .arg("--config")
        .arg(edit_config)
        .arg("--output")
        .arg(output_file.as_ref())
        .assert();

    assert.success().stderr(predicate::str::is_empty());

    output_file
        .assert(predicate::path::is_file())
        .assert(predicate::path::eq_file(expected_file));

    Ok(())
}

#[test]
fn edit_multimsg_sei() -> Result<()> {
    let temp = assert_fs::TempDir::new().unwrap();

    let input_file = Path::new("assets/multimsg-sei.hevc");
    let edit_config = Path::new("assets/example_config.json");

    let output_file = temp.child("output.hevc");
    let expected_file = Path::new("assets/multimsg-sei-example-cfg.hevc");

    let assert = cargo::cargo_bin_cmd!()
        .arg("--input")
        .arg(input_file)
        .arg("--config")
        .arg(edit_config)
        .arg("--output")
        .arg(output_file.as_ref())
        .assert();

    assert.success().stderr(predicate::str::is_empty());

    output_file
        .assert(predicate::path::is_file())
        .assert(predicate::path::eq_file(expected_file));

    Ok(())
}

#[test]
fn edit_partial_config() -> Result<()> {
    let temp = assert_fs::TempDir::new().unwrap();

    let input_file = Path::new("assets/regular.hevc");
    let edit_config = temp.child("config.json");

    // re-writing same metadata results in bit identical output
    edit_config.write_str(
        &serde_json::json!({
            "cll": {
                "max_content_light_level": 1000,
                "max_frame_average_light_level": 400
            }
        })
        .to_string(),
    )?;

    let output_file = temp.child("output.hevc");
    let expected_file = Path::new("assets/regular.hevc");

    let assert = cargo::cargo_bin_cmd!()
        .arg("--input")
        .arg(input_file)
        .arg("--config")
        .arg(edit_config.as_ref())
        .arg("--output")
        .arg(output_file.as_ref())
        .assert();

    assert.success().stderr(predicate::str::is_empty());

    output_file
        .assert(predicate::path::is_file())
        .assert(predicate::path::eq_file(expected_file));

    Ok(())
}

#[test]
fn edit_partial_config_multimsg() -> Result<()> {
    let temp = assert_fs::TempDir::new().unwrap();

    let input_file = Path::new("assets/multimsg-sei.hevc");
    let edit_config = temp.child("config.json");

    // re-writing same metadata results in same metadata in separate SEI NALUs
    edit_config.write_str(
        &serde_json::json!({
            "cll": {
                "max_content_light_level": 1830,
                "max_frame_average_light_level": 547
            }
        })
        .to_string(),
    )?;

    let output_file = temp.child("output.hevc");
    let expected_file = Path::new("assets/multimsg-sei-split.hevc");

    let assert = cargo::cargo_bin_cmd!()
        .arg("--input")
        .arg(input_file)
        .arg("--config")
        .arg(edit_config.as_ref())
        .arg("--output")
        .arg(output_file.as_ref())
        .assert();

    assert.success().stderr(predicate::str::is_empty());

    output_file
        .assert(predicate::path::is_file())
        .assert(predicate::path::eq_file(expected_file));

    Ok(())
}

#[test]
fn insert_missing_metadata() -> Result<()> {
    let temp = assert_fs::TempDir::new().unwrap();

    let input_file = Path::new("assets/regular_no_hdr.hevc");
    let edit_config = Path::new("assets/example_config.json");

    let output_file = temp.child("output.hevc");
    let expected_file = Path::new("assets/regular_no_hdr_example_cfg.hevc");

    let assert = cargo::cargo_bin_cmd!()
        .arg("--input")
        .arg(input_file)
        .arg("--config")
        .arg(edit_config)
        .arg("--output")
        .arg(output_file.as_ref())
        .assert();

    assert.success().stderr(predicate::str::is_empty());

    output_file
        .assert(predicate::path::is_file())
        .assert(predicate::path::eq_file(expected_file));

    Ok(())
}

#[test]
fn insert_missing_metadata_only_cll() -> Result<()> {
    let temp = assert_fs::TempDir::new().unwrap();

    let input_file = Path::new("assets/regular_no_hdr.hevc");
    let edit_config = temp.child("config.json");

    // MDCV isn't in the config, it must not be added to the stream
    edit_config.write_str(
        &serde_json::json!({
            "cll": {
                "max_content_light_level": 1000,
                "max_frame_average_light_level": 400
            }
        })
        .to_string(),
    )?;

    let output_file = temp.child("output.hevc");
    let expected_file = Path::new("assets/regular_no_hdr_cll.hevc");

    let assert = cargo::cargo_bin_cmd!()
        .arg("--input")
        .arg(input_file)
        .arg("--config")
        .arg(edit_config.as_ref())
        .arg("--output")
        .arg(output_file.as_ref())
        .assert();

    assert.success().stderr(predicate::str::is_empty());

    output_file
        .assert(predicate::path::is_file())
        .assert(predicate::path::eq_file(expected_file));

    Ok(())
}

#[test]
fn edit_existing_insert_missing() -> Result<()> {
    let temp = assert_fs::TempDir::new().unwrap();

    // MDCV is present and edited, CLL is missing and added
    let input_file = Path::new("assets/regular_no_cll.hevc");
    let edit_config = Path::new("assets/example_config.json");

    let output_file = temp.child("output.hevc");
    let expected_file = Path::new("assets/regular_no_cll_example_cfg.hevc");

    let assert = cargo::cargo_bin_cmd!()
        .arg("--input")
        .arg(input_file)
        .arg("--config")
        .arg(edit_config)
        .arg("--output")
        .arg(output_file.as_ref())
        .assert();

    assert.success().stderr(predicate::str::is_empty());

    output_file
        .assert(predicate::path::is_file())
        .assert(predicate::path::eq_file(expected_file));

    Ok(())
}

#[test]
fn insert_is_stable() -> Result<()> {
    let temp = assert_fs::TempDir::new().unwrap();

    // Metadata was already added, re-running doesn't add it a second time
    let input_file = Path::new("assets/regular_no_hdr_example_cfg.hevc");
    let edit_config = Path::new("assets/example_config.json");

    let output_file = temp.child("output.hevc");
    let expected_file = Path::new("assets/regular_no_hdr_example_cfg.hevc");

    let assert = cargo::cargo_bin_cmd!()
        .arg("--input")
        .arg(input_file)
        .arg("--config")
        .arg(edit_config)
        .arg("--output")
        .arg(output_file.as_ref())
        .assert();

    assert.success().stderr(predicate::str::is_empty());

    output_file
        .assert(predicate::path::is_file())
        .assert(predicate::path::eq_file(expected_file));

    Ok(())
}

#[test]
fn insert_single_per_stream() -> Result<()> {
    let temp = assert_fs::TempDir::new().unwrap();

    let input_file = Path::new("assets/regular_no_hdr.hevc");
    let edit_config = Path::new("assets/example_config.json");

    let output_file = temp.child("output.hevc");
    let expected_file = Path::new("assets/regular_no_hdr_single_insert.hevc");

    let assert = cargo::cargo_bin_cmd!()
        .arg("--input")
        .arg(input_file)
        .arg("--config")
        .arg(edit_config)
        .arg("--single-insert")
        .arg("--output")
        .arg(output_file.as_ref())
        .assert();

    assert.success().stderr(predicate::str::is_empty());

    output_file
        .assert(predicate::path::is_file())
        .assert(predicate::path::eq_file(expected_file));

    Ok(())
}

#[test]
fn single_insert_removes_other_gops() -> Result<()> {
    let temp = assert_fs::TempDir::new().unwrap();

    // The stream has metadata in every GOP, only the first one is kept
    let input_file = Path::new("assets/regular.hevc");
    let edit_config = Path::new("assets/example_config.json");

    let output_file = temp.child("output.hevc");
    let expected_file = Path::new("assets/regular_single_insert.hevc");

    let assert = cargo::cargo_bin_cmd!()
        .arg("--input")
        .arg(input_file)
        .arg("--config")
        .arg(edit_config)
        .arg("--single-insert")
        .arg("--output")
        .arg(output_file.as_ref())
        .assert();

    assert.success().stderr(predicate::str::is_empty());

    output_file
        .assert(predicate::path::is_file())
        .assert(predicate::path::eq_file(expected_file));

    Ok(())
}

#[test]
fn single_insert_single_gop_stream() -> Result<()> {
    let temp = assert_fs::TempDir::new().unwrap();

    // Only one GOP, --single-insert changes nothing compared to a regular edit
    let input_file = Path::new("assets/multimsg-sei.hevc");
    let edit_config = Path::new("assets/example_config.json");

    let output_file = temp.child("output.hevc");
    let expected_file = Path::new("assets/multimsg-sei-example-cfg.hevc");

    let assert = cargo::cargo_bin_cmd!()
        .arg("--input")
        .arg(input_file)
        .arg("--config")
        .arg(edit_config)
        .arg("--single-insert")
        .arg("--output")
        .arg(output_file.as_ref())
        .assert();

    assert.success().stderr(predicate::str::is_empty());

    output_file
        .assert(predicate::path::is_file())
        .assert(predicate::path::eq_file(expected_file));

    Ok(())
}

#[test]
fn single_insert_partial_config() -> Result<()> {
    let temp = assert_fs::TempDir::new().unwrap();

    // Config only sets the luminance: the kept MDCV keeps the stream primaries,
    // the second GOP's MDCV is removed, and CLL (not in the config) is untouched
    let input_file = Path::new("assets/regular.hevc");
    let edit_config = temp.child("config.json");

    edit_config.write_str(
        &serde_json::json!({
            "mdcv": {
                "max_display_mastering_luminance": 2000
            }
        })
        .to_string(),
    )?;

    let output_file = temp.child("output.hevc");
    let expected_file = Path::new("assets/regular_single_insert_partial.hevc");

    let assert = cargo::cargo_bin_cmd!()
        .arg("--input")
        .arg(input_file)
        .arg("--config")
        .arg(edit_config.as_ref())
        .arg("--single-insert")
        .arg("--output")
        .arg(output_file.as_ref())
        .assert();

    assert.success().stderr(predicate::str::is_empty());

    output_file
        .assert(predicate::path::is_file())
        .assert(predicate::path::eq_file(expected_file));

    Ok(())
}

#[test]
fn insert_incomplete_config() -> Result<()> {
    let temp = assert_fs::TempDir::new().unwrap();

    let input_file = Path::new("assets/regular_no_hdr.hevc");
    let edit_config = temp.child("config.json");

    edit_config.write_str(
        &serde_json::json!({
            "cll": {
                "max_content_light_level": 1000
            }
        })
        .to_string(),
    )?;

    let assert = cargo::cargo_bin_cmd!()
        .arg("--input")
        .arg(input_file)
        .arg("--config")
        .arg(edit_config.as_ref())
        .arg("--output")
        .arg(temp.child("output.hevc").as_ref())
        .assert();

    assert
        .failure()
        .stderr(predicate::str::contains("max_frame_average_light_level"));

    Ok(())
}
