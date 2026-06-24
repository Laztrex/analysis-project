pub mod combinators;
pub mod primitive_parsers;
pub mod types;

pub use combinators::*;
pub use types::*;

pub fn just_parse<T: Parsable>(input: &str) -> Result<(&str, T), ()> {
    T::parser().parse(input)
}

pub fn parse_log_line(input: &str) -> Result<(&str, LogLine), ()> {
    <LogLine as Parsable>::parser().parse(input)
}

#[cfg(test)]
mod tests;
