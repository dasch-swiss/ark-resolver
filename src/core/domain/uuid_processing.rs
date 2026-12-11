use crate::domain::check_digit;
use crate::errors::uuid_processing::UuidProcessingError;

pub fn add_check_digit_and_escape(uuid: &str) -> Result<String, UuidProcessingError> {
    let check_digit =
        check_digit::calculate_check_digit(uuid).map_err(UuidProcessingError::CheckDigitError)?;

    let uuid_with_check_digit = format!("{uuid}{check_digit}");
    Ok(uuid_with_check_digit.replace('-', "="))
}

pub fn unescape_and_validate_uuid(
    ark_url: &str,
    escaped_uuid: &str,
) -> Result<String, UuidProcessingError> {
    if escaped_uuid.is_empty() {
        return Err(UuidProcessingError::EmptyUuid(ark_url.to_string()));
    }

    let unescaped_uuid = escaped_uuid.replace('=', "-");
    if unescaped_uuid.is_empty() {
        return Err(UuidProcessingError::EmptyUuid(ark_url.to_string()));
    }
    let is_valid =
        check_digit::is_valid(&unescaped_uuid).map_err(UuidProcessingError::CheckDigitError)?;

    if !is_valid {
        return Err(UuidProcessingError::InvalidArkId(ark_url.to_string()));
    }

    Ok(unescaped_uuid[..unescaped_uuid.len() - 1].to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_add_check_digit_and_escape_basic() {
        let uuid = "0001-12345678-abcd-ef12-3456-789012345678";
        let result = add_check_digit_and_escape(uuid).unwrap();

        assert!(result.contains("0001=12345678=abcd=ef12=3456=789012345678"));
        assert!(!result.contains('-'));
        assert!(result.len() > uuid.len());
    }

    #[test]
    fn test_add_check_digit_and_escape_no_hyphens() {
        let uuid = "000112345678abcdef123456789012345678";
        let result = add_check_digit_and_escape(uuid).unwrap();

        assert_eq!(result.len(), uuid.len() + 1);
        assert!(!result.contains('-'));
        assert!(!result.contains('='));
    }

    #[test]
    fn test_unescape_and_validate_uuid_valid() {
        let original_uuid = "0001-12345678-abcd-ef12-3456-789012345678";
        let escaped_with_check = add_check_digit_and_escape(original_uuid).unwrap();

        let result = unescape_and_validate_uuid("ark:/test", &escaped_with_check).unwrap();

        assert_eq!(result, original_uuid);
    }

    #[test]
    fn test_unescape_and_validate_uuid_invalid_check_digit() {
        let escaped_uuid = "0001=12345678=abcd=ef12=3456=789012345678X";

        let result = unescape_and_validate_uuid("ark:/test", escaped_uuid);

        assert!(result.is_err());
        assert!(matches!(
            result.unwrap_err(),
            UuidProcessingError::InvalidArkId(_)
        ));
    }

    #[test]
    fn test_unescape_and_validate_uuid_empty_input() {
        let result = unescape_and_validate_uuid("ark:/test", "");

        assert!(result.is_err());
        assert!(matches!(
            result.unwrap_err(),
            UuidProcessingError::EmptyUuid(_)
        ));
    }

    #[test]
    fn test_round_trip_processing() {
        let original_uuid = "0002-70aWaB2kWsuiN6ujYgM0ZQ";

        let escaped = add_check_digit_and_escape(original_uuid).unwrap();

        let recovered = unescape_and_validate_uuid("ark:/test", &escaped).unwrap();

        assert_eq!(recovered, original_uuid);
    }

    #[test]
    fn test_escaping_behavior() {
        let uuid_with_hyphens = "a-b-c-d-e";
        let escaped = add_check_digit_and_escape(uuid_with_hyphens).unwrap();

        assert!(!escaped.contains('-'));
        assert!(escaped.contains('='));

        let unescaped_portion = escaped.replace('=', "-");
        assert!(unescaped_portion.contains('-'));
        assert!(!unescaped_portion.contains('='));
    }

    #[test]
    fn test_known_python_parity_cases() {
        let test_cases = vec![
            (
                "0001-12345678-abcd-ef12-3456-789012345678",
                "0001=12345678=abcd=ef12=3456=789012345678U",
            ),
            (
                "0002-70aWaB2kWsuiN6ujYgM0ZQ",
                "0002=70aWaB2kWsuiN6ujYgM0ZQ5",
            ),
            ("0003-abc123def456", "0003=abc123def4560"),
            (
                "000112345678abcdef123456789012345678",
                "000112345678abcdef1234567890123456789",
            ),
            ("a-b-c-d-e", "a=b=c=d=e8"),
            (
                "test-uuid-with-many-hyphens-here",
                "test=uuid=with=many=hyphens=here7",
            ),
            ("singleword", "singlewordn"),
            (
                "0000-0000-0000-0000-0000-000000000000",
                "0000=0000=0000=0000=0000=000000000000A",
            ),
        ];

        for (input, expected) in test_cases {
            let result = add_check_digit_and_escape(input).unwrap();
            assert_eq!(
                result, expected,
                "Python parity failed for input: {}",
                input
            );
        }
    }

    #[test]
    fn test_cross_implementation_compatibility() {
        let python_generated_cases = vec![
            (
                "0001-12345678-abcd-ef12-3456-789012345678",
                "0001=12345678=abcd=ef12=3456=789012345678U",
            ),
            (
                "0002-70aWaB2kWsuiN6ujYgM0ZQ",
                "0002=70aWaB2kWsuiN6ujYgM0ZQ5",
            ),
            ("0003-abc123def456", "0003=abc123def4560"),
        ];

        for (original_uuid, python_escaped) in python_generated_cases {
            let rust_escaped = add_check_digit_and_escape(original_uuid).unwrap();
            assert_eq!(
                rust_escaped, python_escaped,
                "Rust should match Python output for: {}",
                original_uuid
            );

            let recovered = unescape_and_validate_uuid("ark:/test", python_escaped).unwrap();
            assert_eq!(
                recovered, original_uuid,
                "Rust should recover Python-escaped UUID: {}",
                python_escaped
            );
        }
    }
}
