use super::combinators::Parser;
use std::num::NonZeroU32;

/// Парсер беззнакового 32-битного числа (десятичного или шестнадцатеричного с префиксом `0x`).
/// Возвращает `NonZeroU32`, т.е. ноль недопустим.
#[derive(Debug, Clone, Copy)]
pub struct U32;
impl Parser for U32 {
    type Dest = NonZeroU32;
    fn parse<'a>(&self, input: &'a str) -> Result<(&'a str, Self::Dest), ()> {
        let (remaining, is_hex) = input
            .strip_prefix("0x")
            .map_or((input, false), |rem| (rem, true));
        let end_idx = remaining
            .char_indices()
            .find_map(|(idx, c)| match (is_hex, c) {
                (true, 'a'..='f' | '0'..='9' | 'A'..='F') => None,
                (false, '0'..='9') => None,
                _ => Some(idx),
            })
            .unwrap_or(remaining.len());
        let value = u32::from_str_radix(&remaining[..end_idx], if is_hex { 16 } else { 10 })
            .map_err(|_| ())?;
        let value = NonZeroU32::new(value).ok_or(())?;
        Ok((&remaining[end_idx..], value))
    }
}

/// Парсер одного байта
#[derive(Debug, Clone, Copy)]
pub struct Byte;
impl Parser for Byte {
    type Dest = u8;
    fn parse<'a>(&self, input: &'a str) -> Result<(&'a str, Self::Dest), ()> {
        let (to_parse, remaining) = input.split_at_checked(2).ok_or(())?;
        if !to_parse.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(());
        }
        let value = u8::from_str_radix(to_parse, 16).map_err(|_| ())?;
        Ok((remaining, value))
    }
}
