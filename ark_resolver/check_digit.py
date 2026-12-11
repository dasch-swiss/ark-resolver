#!/usr/bin/env python3

# Copyright © 2021 - 2025 Swiss National Data and Service Center for the Humanities and/or DaSCH Service Platform contributors.
# SPDX-License-Identifier: Apache-2.0


base64url_alphabet = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_"
base64url_alphabet_length = len(base64url_alphabet)


class CheckDigitException(Exception):
    def __init__(self, message: str) -> None:
        self.message = message


def is_valid(code: str) -> bool:
    if code is None or 0 == len(code):
        return False

    try:
        modulus_result = calculate_modulus(code, True)
        return modulus_result == 0
    except CheckDigitException:
        return False


def calculate_check_digit(code: str) -> str:
    if code is None or 0 == len(code):
        raise CheckDigitException("No code provided")

    modulus_result = calculate_modulus(code, False)
    char_value = (base64url_alphabet_length - modulus_result) % base64url_alphabet_length
    return to_check_digit(char_value)


def calculate_modulus(code: str, includes_check_digit: bool) -> int:
    length = len(code)

    if not includes_check_digit:
        length += 1

    total = 0
    i = 0

    while i < len(code):
        right_pos = length - i
        char_value = to_int(code[i])
        total += weighted_value(char_value, right_pos)
        i += 1

    if total == 0:
        raise CheckDigitException(f"Invalid code: {code}")

    return total % base64url_alphabet_length


def weighted_value(char_value: int, right_pos: int) -> int:
    return char_value * right_pos


def to_int(char: str) -> int:
    char_value = base64url_alphabet.find(char)

    if char_value == -1:
        raise CheckDigitException(f"Invalid base64url character: '{char}'")

    return char_value


def to_check_digit(char_value: int) -> str:
    if char_value < 0 or char_value >= base64url_alphabet_length:
        raise CheckDigitException(f"Invalid character value: {char_value}")

    return base64url_alphabet[char_value]
