use crate::domain::uuid_processing;
use crate::errors::uuid_processing::UuidProcessingError;

pub struct ArkUuidProcessor;

impl ArkUuidProcessor {
    pub fn new() -> Self {
        Self
    }

    pub fn add_check_digit_and_escape(&self, uuid: &str) -> Result<String, UuidProcessingError> {
        uuid_processing::add_check_digit_and_escape(uuid)
    }

    pub fn unescape_and_validate_uuid(
        &self,
        ark_url: &str,
        escaped_uuid: &str,
    ) -> Result<String, UuidProcessingError> {
        uuid_processing::unescape_and_validate_uuid(ark_url, escaped_uuid)
    }

    pub fn process_uuid_for_ark(&self, uuid: &str) -> Result<String, UuidProcessingError> {
        self.add_check_digit_and_escape(uuid)
    }

    pub fn extract_uuid_from_ark(
        &self,
        ark_url: &str,
        escaped_uuid: &str,
    ) -> Result<String, UuidProcessingError> {
        self.unescape_and_validate_uuid(ark_url, escaped_uuid)
    }
}

impl Default for ArkUuidProcessor {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_processor_add_check_digit_and_escape() {
        let processor = ArkUuidProcessor::new();

        let uuid = "0001-12345678-abcd-ef12-3456-789012345678";
        let result = processor.add_check_digit_and_escape(uuid).unwrap();

        assert!(result.contains("0001=12345678=abcd=ef12=3456=789012345678"));
        assert!(!result.contains('-'));
        assert!(result.len() > uuid.len());
    }

    #[test]
    fn test_processor_unescape_and_validate_uuid() {
        let processor = ArkUuidProcessor::new();

        let original_uuid = "0001-12345678-abcd-ef12-3456-789012345678";
        let escaped_with_check = processor.add_check_digit_and_escape(original_uuid).unwrap();

        let result = processor
            .unescape_and_validate_uuid("ark:/test", &escaped_with_check)
            .unwrap();

        assert_eq!(result, original_uuid);
    }

    #[test]
    fn test_processor_round_trip_processing() {
        let processor = ArkUuidProcessor::new();

        let original_uuid = "0002-70aWaB2kWsuiN6ujYgM0ZQ";

        let escaped = processor.add_check_digit_and_escape(original_uuid).unwrap();

        let recovered = processor
            .unescape_and_validate_uuid("ark:/test", &escaped)
            .unwrap();

        assert_eq!(recovered, original_uuid);
    }

    #[test]
    fn test_processor_process_uuid_for_ark() {
        let processor = ArkUuidProcessor::new();

        let uuid = "0003-abc123def456";
        let result = processor.process_uuid_for_ark(uuid).unwrap();

        let direct_result = processor.add_check_digit_and_escape(uuid).unwrap();
        assert_eq!(result, direct_result);
    }

    #[test]
    fn test_processor_extract_uuid_from_ark() {
        let processor = ArkUuidProcessor::new();

        let original_uuid = "0002-70aWaB2kWsuiN6ujYgM0ZQ";
        let escaped = processor.add_check_digit_and_escape(original_uuid).unwrap();

        let extracted = processor
            .extract_uuid_from_ark("ark:/test", &escaped)
            .unwrap();

        let direct_result = processor
            .unescape_and_validate_uuid("ark:/test", &escaped)
            .unwrap();
        assert_eq!(extracted, direct_result);
        assert_eq!(extracted, original_uuid);
    }

    #[test]
    fn test_processor_invalid_check_digit() {
        let processor = ArkUuidProcessor::new();

        let escaped_uuid = "0001=12345678=abcd=ef12=3456=789012345678X";

        let result = processor.unescape_and_validate_uuid("ark:/test", escaped_uuid);

        assert!(result.is_err());
        assert!(matches!(
            result.unwrap_err(),
            UuidProcessingError::InvalidArkId(_)
        ));
    }

    #[test]
    fn test_processor_empty_input() {
        let processor = ArkUuidProcessor::new();

        let result = processor.unescape_and_validate_uuid("ark:/test", "");

        assert!(result.is_err());
        assert!(matches!(
            result.unwrap_err(),
            UuidProcessingError::EmptyUuid(_)
        ));
    }

    #[test]
    fn test_processor_python_parity_cases() {
        let processor = ArkUuidProcessor::new();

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
        ];

        for (input, expected) in test_cases {
            let result = processor.add_check_digit_and_escape(input).unwrap();
            assert_eq!(
                result, expected,
                "Python parity failed for input: {}",
                input
            );
        }
    }

    #[test]
    fn test_processor_default() {
        let processor = ArkUuidProcessor;

        let uuid = "0001-12345678-abcd-ef12-3456-789012345678";
        let result = processor.add_check_digit_and_escape(uuid).unwrap();

        assert!(result.contains("0001=12345678=abcd=ef12=3456=789012345678"));
        assert!(!result.contains('-'));
    }
}
