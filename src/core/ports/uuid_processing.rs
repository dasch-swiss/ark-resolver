use crate::errors::uuid_processing::UuidProcessingError;

pub trait UuidProcessingPort {
    fn add_check_digit_and_escape(&self, uuid: &str) -> Result<String, UuidProcessingError>;

    fn unescape_and_validate_uuid(
        &self,
        ark_url: &str,
        escaped_uuid: &str,
    ) -> Result<String, UuidProcessingError>;

    fn process_uuid_for_ark(&self, uuid: &str) -> Result<String, UuidProcessingError>;

    fn extract_uuid_from_ark(
        &self,
        ark_url: &str,
        escaped_uuid: &str,
    ) -> Result<String, UuidProcessingError>;
}
