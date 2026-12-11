use crate::errors::check_digit::CheckDigitError;

pub trait CheckDigitPort {
    fn is_valid(&self, code: &str) -> Result<bool, CheckDigitError>;

    fn calculate_check_digit(&self, code: &str) -> Result<char, CheckDigitError>;

    fn calculate_modulus(
        &self,
        code: &str,
        includes_check_digit: bool,
    ) -> Result<usize, CheckDigitError>;

    fn weighted_value(&self, char_value: usize, right_pos: usize) -> usize;

    fn to_int(&self, ch: char) -> Result<usize, CheckDigitError>;

    fn to_check_digit(&self, char_value: i32) -> Result<char, CheckDigitError>;

    fn add_check_digit(&self, code: &str) -> Result<String, CheckDigitError>;

    fn validate_and_strip_check_digit(
        &self,
        code_with_check_digit: &str,
    ) -> Result<String, CheckDigitError>;
}
