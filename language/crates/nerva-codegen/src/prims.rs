// generated from the interpreter's dispatch table (nerva-interp call.rs) and nerva-runtime text.rs
/// Primitives that nerva-runtime provides as `nerva_runtime::<module>::call(name, &args)`.
pub(crate) const MODULES: &[(&str, &[&str])] = &[
    ("chars", &["std_digit_value", "std_is_alpha", "std_is_alphanumeric", "std_is_digit", "std_is_lower", "std_is_punctuation", "std_is_space", "std_is_upper"]),
    ("csv", &["std_csv_parse", "std_csv_write"]),
    ("datetime", &["std_date_add_business_days", "std_date_add_days", "std_date_add_months", "std_date_day", "std_date_day_of_year", "std_date_days_in_month", "std_date_diff_days", "std_date_end_of_month", "std_date_format_timestamp", "std_date_from_unix", "std_date_is_leap", "std_date_is_weekend", "std_date_iso_week", "std_date_make", "std_date_month", "std_date_months_between", "std_date_parse_timestamp", "std_date_quarter", "std_date_start_of_month", "std_date_to_unix", "std_date_valid", "std_date_weekday", "std_date_year", "std_local_date", "std_local_time", "std_offset_format", "std_offset_parse", "std_rfc3339_format", "std_rfc3339_parse", "std_timestamp_add", "std_timestamp_diff"]),
    ("durations", &["std_duration_format", "std_duration_parse"]),
    ("errorops", &["std_error_chain", "std_error_outer", "std_error_root", "std_error_unwrap", "std_error_wrap"]),
    ("fmtops", &["std_bytes", "std_fixed", "std_ordinal", "std_percent", "std_thousands"]),
    ("hashops", &["std_crc32", "std_crc32_bytes", "std_hmac_sha256", "std_hmac_sha256_bytes", "std_rsa_verify_sha256", "std_secure_equals", "std_sha256", "std_sha256_bytes", "std_sha512", "std_sha512_bytes"]),
    ("jsonlines", &["std_jsonl_from_array", "std_jsonl_parse", "std_jsonl_to_array", "std_jsonl_write"]),
    ("jsonpath", &["std_json_at", "std_json_bool_at", "std_json_compact", "std_json_decimal_at", "std_json_integer_at", "std_json_keys_at", "std_json_length_at", "std_json_merge", "std_json_remove_at", "std_json_set_at", "std_json_text_at"]),
    ("numops", &["std_checked_add", "std_checked_div", "std_checked_mul", "std_checked_rem", "std_checked_sub", "std_clamp", "std_div_euclid", "std_gcd", "std_isqrt", "std_lcm", "std_max_decimal", "std_max_of", "std_min_decimal", "std_min_of", "std_parse_decimal", "std_pow", "std_rem_euclid", "std_saturating_add", "std_saturating_sub", "std_sign", "std_sum", "std_sum_decimal"]),
    ("regexops", &["std_regex_captures", "std_regex_escape", "std_regex_find", "std_regex_find_all", "std_regex_matches", "std_regex_replace", "std_regex_split", "std_regex_valid"]),
    ("url", &["std_percent_decode", "std_percent_encode", "std_query_encode", "std_query_get", "std_query_keys", "std_url_fragment", "std_url_host", "std_url_path", "std_url_port", "std_url_query", "std_url_scheme"]),
    ("zones", &["std_zone_offset", "std_zone_to_unix", "std_zone_valid"]),
];

/// Primitives `nerva_runtime::core::builtin` runs (pure text, integer and list functions).
pub(crate) const PURE: &[&str] = &["abs", "append", "bit_and", "bit_or", "bit_xor", "concat", "crc32", "div", "get", "length", "max", "min", "rem", "reverse", "shift_left", "shift_right", "slice", "std_char_code", "std_char_from", "std_chars", "std_compare", "std_contains_text", "std_delete_chars", "std_ends_with", "std_eq_ignore_case", "std_find", "std_last_index_of", "std_lower", "std_pad_left", "std_pad_right", "std_parse_int", "std_path_extension", "std_path_file_name", "std_path_join", "std_path_normalize", "std_path_parent", "std_reject_prefix", "std_repeat", "std_replace", "std_sort_integer", "std_sort_lines", "std_sort_text", "std_squeeze_chars", "std_substring", "std_text_after", "std_text_before", "std_text_bytes", "std_text_count", "std_text_is_blank", "std_text_lines", "std_text_parse_bool", "std_text_replace_first", "std_text_strip_prefix", "std_text_strip_suffix", "std_text_title_case", "std_text_words", "std_translate", "std_trim", "std_truncate", "std_upper", "std_zip_text"];

const ENCODING: &[&str] = &["std_hex_encode", "std_hex_decode", "std_base64_encode", "std_base64_decode", "std_base64url_encode", "std_base64url_decode"];

/// The Rust path of the runtime function that runs primitive `name`, when it needs no capability.
pub(crate) fn route(name: &str) -> Option<String> {
    let module = if let Some((m, _)) = MODULES.iter().find(|(_, names)| names.contains(&name)) {
        m
    } else if ENCODING.contains(&name) {
        "encoding"
    } else if name.starts_with("std_bytes_") {
        "bytes"
    } else if name != "std_map_with" && name != "std_result_map_err" && ["std_map_", "std_set_", "std_option_", "std_result_"].iter().any(|p| name.starts_with(p)) {
        "collections"
    } else {
        return None;
    };
    Some(format!("nerva_runtime::{module}::call"))
}

/// Host primitives that run on the real machine: `nerva_runtime::host::<name>`.
pub(crate) const HOST: &[&str] = &["env_or", "env_get", "args", "state_get", "state_set", "state_delete", "state_keys", "config_load", "config_text", "config_integer", "config_bool", "config_secret", "reveal", "now", "monotonic_ms", "pause", "temp_path", "read_file", "write_file", "random_int", "env_list", "read_stdin", "out", "err", "row_fields", "s3_presign", "std_log_write", "std_log_lines", "std_process_run", "std_process_run_within"];

/// Filesystem built-ins on the real disk (`host::fs`).
pub(crate) const FS: &[&str] = &["append_file", "remove_file", "remove_dir", "create_dir", "create_dir_all", "rename", "copy_file", "list_dir", "path_kind", "file_size", "read_link", "canonicalize", "current_dir", "make_link", "touch"];

/// Byte-file built-ins on the real disk (`host::bytes_io`).
pub(crate) const BYTES_IO: &[&str] = &["read_bytes", "write_bytes", "append_bytes"];

/// The untyped JSON built-ins (`nerva_runtime::jsonops::NAMES`; a unit test keeps the two lists equal).
pub(crate) const JSON: &[&str] = &["std_json_get", "std_json_kind", "std_json_valid", "std_json_items", "std_json_kinds", "std_json_array", "std_json_set", "std_json_pretty"];

/// The higher-order built-ins (`nerva_runtime::hof::NAMES`) that call a function by name.
pub(crate) const HOF: &[&str] = &["std_group_by", "std_count_by", "std_sort_by", "std_sort_by_desc", "std_find_by", "std_filter_by", "std_remove_by", "std_replace_by", "std_result_map_err", "std_try_fold", "std_map_with"];

#[cfg(test)]
mod tests {
    #[test]
    fn the_hof_list_matches_the_runtime() {
        for n in super::HOF {
            assert!(nerva_runtime::hof::NAMES.contains(n), "{n}");
        }
    }

    #[test]
    fn the_json_list_matches_the_runtime() {
        assert_eq!(super::JSON, nerva_runtime::jsonops::NAMES);
    }
}

/// The HTTP client built-ins; they need the runtime's `webclient` feature (an HTTP library), so only programs that call one pay for it.
pub(crate) const WEBCLIENT: &[&str] = &["std_http_get", "std_http_post", "std_http_get_bytes", "std_http_post_bytes"];
