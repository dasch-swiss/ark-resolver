use crate::domain::check_digit;
use crate::errors::check_digit::CheckDigitError;

pub struct CheckDigitValidator;

impl CheckDigitValidator {
    pub fn new() -> Self {
        Self
    }

    pub fn is_valid(&self, code: &str) -> Result<bool, CheckDigitError> {
        check_digit::is_valid(code)
    }

    pub fn calculate_check_digit(&self, code: &str) -> Result<char, CheckDigitError> {
        check_digit::calculate_check_digit(code)
    }

    pub fn calculate_modulus(
        &self,
        code: &str,
        includes_check_digit: bool,
    ) -> Result<usize, CheckDigitError> {
        check_digit::calculate_modulus(code, includes_check_digit)
    }

    pub fn weighted_value(&self, char_value: usize, right_pos: usize) -> usize {
        check_digit::weighted_value(char_value, right_pos)
    }

    pub fn to_int(&self, ch: char) -> Result<usize, CheckDigitError> {
        check_digit::to_int(ch)
    }

    pub fn to_check_digit(&self, char_value: i32) -> Result<char, CheckDigitError> {
        check_digit::to_check_digit(char_value)
    }

    pub fn add_check_digit(&self, code: &str) -> Result<String, CheckDigitError> {
        let check_digit_char = self.calculate_check_digit(code)?;
        Ok(format!("{code}{check_digit_char}"))
    }

    pub fn validate_and_strip_check_digit(
        &self,
        code_with_check_digit: &str,
    ) -> Result<String, CheckDigitError> {
        if !self.is_valid(code_with_check_digit)? {
            return Err(CheckDigitError::InvalidCode(
                code_with_check_digit.to_string(),
            ));
        }

        if code_with_check_digit.is_empty() {
            return Err(CheckDigitError::EmptyCode);
        }

        let code_without_check_digit = &code_with_check_digit[..code_with_check_digit.len() - 1];
        Ok(code_without_check_digit.to_string())
    }
}

impl Default for CheckDigitValidator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_validator_is_valid() {
        let validator = CheckDigitValidator::new();

        assert!(validator.is_valid("cmfk1DMHRBiR4-_6HXpEFAn").unwrap());

        assert!(!validator.is_valid("cmfk1DMHRBiR4-_6HXpEFA").unwrap());

        assert!(!validator.is_valid("").unwrap());

        assert!(!validator.is_valid("cmfk1DMHRBiR4-_6HXpEFA@").unwrap());
    }

    #[test]
    fn test_validator_calculate_check_digit() {
        let validator = CheckDigitValidator::new();

        let code = "cmfk1DMHRBiR4-_6HXpEFA";
        let result = validator.calculate_check_digit(code).unwrap();
        assert_eq!(result, 'n');

        let code_with_check_digit = format!("{code}{result}");
        assert!(validator.is_valid(&code_with_check_digit).unwrap());
    }

    #[test]
    fn test_validator_add_check_digit() {
        let validator = CheckDigitValidator::new();

        let code = "cmfk1DMHRBiR4-_6HXpEFA";
        let result = validator.add_check_digit(code).unwrap();
        assert_eq!(result, "cmfk1DMHRBiR4-_6HXpEFAn");

        assert!(validator.is_valid(&result).unwrap());
    }

    #[test]
    fn test_validator_validate_and_strip_check_digit() {
        let validator = CheckDigitValidator::new();

        let code_with_check_digit = "cmfk1DMHRBiR4-_6HXpEFAn";
        let result = validator
            .validate_and_strip_check_digit(code_with_check_digit)
            .unwrap();
        assert_eq!(result, "cmfk1DMHRBiR4-_6HXpEFA");
    }

    #[test]
    fn test_validator_validate_and_strip_check_digit_invalid() {
        let validator = CheckDigitValidator::new();

        let invalid_code = "cmfk1DMHRBiR4-_6HXpEFAx";
        assert!(validator
            .validate_and_strip_check_digit(invalid_code)
            .is_err());
    }

    #[test]
    fn test_validator_calculate_modulus() {
        let validator = CheckDigitValidator::new();

        let code = "cmfk1DMHRBiR4-_6HXpEFAn";
        let result = validator.calculate_modulus(code, true).unwrap();
        assert_eq!(result, 0);
    }

    #[test]
    fn test_validator_to_int() {
        let validator = CheckDigitValidator::new();

        assert_eq!(validator.to_int('A').unwrap(), 0);
        assert_eq!(validator.to_int('Z').unwrap(), 25);
        assert_eq!(validator.to_int('a').unwrap(), 26);
        assert_eq!(validator.to_int('z').unwrap(), 51);
        assert_eq!(validator.to_int('0').unwrap(), 52);
        assert_eq!(validator.to_int('9').unwrap(), 61);
        assert_eq!(validator.to_int('-').unwrap(), 62);
        assert_eq!(validator.to_int('_').unwrap(), 63);

        assert!(validator.to_int('@').is_err());
    }

    #[test]
    fn test_validator_to_check_digit() {
        let validator = CheckDigitValidator::new();

        assert_eq!(validator.to_check_digit(0).unwrap(), 'A');
        assert_eq!(validator.to_check_digit(25).unwrap(), 'Z');
        assert_eq!(validator.to_check_digit(26).unwrap(), 'a');
        assert_eq!(validator.to_check_digit(51).unwrap(), 'z');
        assert_eq!(validator.to_check_digit(52).unwrap(), '0');
        assert_eq!(validator.to_check_digit(61).unwrap(), '9');
        assert_eq!(validator.to_check_digit(62).unwrap(), '-');
        assert_eq!(validator.to_check_digit(63).unwrap(), '_');

        assert!(validator.to_check_digit(-1).is_err());
        assert!(validator.to_check_digit(64).is_err());
    }

    #[test]
    fn test_validator_weighted_value() {
        let validator = CheckDigitValidator::new();

        assert_eq!(validator.weighted_value(5, 3), 15);
        assert_eq!(validator.weighted_value(0, 10), 0);
    }

    #[test]
    fn test_validator_default() {
        let validator = CheckDigitValidator;
        assert!(validator.is_valid("cmfk1DMHRBiR4-_6HXpEFAn").unwrap());
    }
}
