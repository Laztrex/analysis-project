/// Трейт для парсеров: преобразует входную строку в значение типа `Self::Dest`.
pub trait Parser {
    type Dest;
    fn parse<'a>(&self, input: &'a str) -> Result<(&'a str, Self::Dest), ()>;
}

/// Трейт для типов, которые могут быть распарсены из строки.
pub trait Parsable: Sized {
    type Parser: Parser<Dest = Self>;
    fn parser() -> Self::Parser;
}

/// Распарсить строку в кавычках с поддержкой экранирования.
///
/// # Args
/// * `input` — строка, начинающаяся с `"` и содержащая экранированные символы.
///
/// # Returns
/// `Result<(&str, String), ()>` — оставшаяся часть и распарсенная строка без кавычек.
pub fn do_unquote(input: &str) -> Result<(&str, String), ()> {
    let mut result = String::new();
    let mut escaped_now = false;
    let mut chars = input.strip_prefix('"').ok_or(())?.chars();
    while let Some(c) = chars.next() {
        match (c, escaped_now) {
            ('"' | '\\', true) => {
                result.push(c);
                escaped_now = false;
            }
            ('\\', false) => escaped_now = true,
            ('"', false) => return Ok((chars.as_str(), result)),
            (c, _) => {
                result.push(c);
                escaped_now = false;
            }
        }
    }
    Err(())
}

/// Упрощённая версия распарсивания кавычек без экранирования.
pub fn do_unquote_non_escaped(input: &str) -> Result<(&str, String), ()> {
    let input = input.strip_prefix('"').ok_or(())?;
    let quote_byteidx = input.find('"').ok_or(())?;
    if 0 == quote_byteidx || Some("\\") == input.get(quote_byteidx - 1..quote_byteidx) {
        return Err(());
    }
    Ok((
        &input[1 + quote_byteidx..],
        input[..quote_byteidx].to_string(),
    ))
}

/// Парсер для строки в кавычках (с экранированием).
#[derive(Debug, Clone, Copy)]
pub struct Unquote;
impl Parser for Unquote {
    type Dest = String;
    fn parse<'a>(&self, input: &'a str) -> Result<(&'a str, Self::Dest), ()> {
        do_unquote(input)
    }
}
/// Конструктор `Unquote`.
pub fn unquote() -> Unquote {
    Unquote
}

/// Парсер фиксированного текстового тега.
#[derive(Debug, Clone, Copy)]
pub struct Tag {
    pub tag: &'static str,
}
impl Parser for Tag {
    type Dest = ();
    fn parse<'a>(&self, input: &'a str) -> Result<(&'a str, Self::Dest), ()> {
        input.strip_prefix(self.tag).map(|rem| (rem, ())).ok_or(())
    }
}
/// Конструктор `Tag`.
pub fn tag(tag: &'static str) -> Tag {
    Tag { tag }
}

/// Парсер тега, заключённого в кавычки (без экранирования).
#[derive(Debug, Clone, Copy)]
pub struct QuotedTag(pub Tag);
impl Parser for QuotedTag {
    type Dest = ();
    fn parse<'a>(&self, input: &'a str) -> Result<(&'a str, Self::Dest), ()> {
        let (remaining, candidate) = do_unquote_non_escaped(input)?;
        if self.0.parse(&candidate)?.0.is_empty() {
            Ok((remaining, ()))
        } else {
            Err(())
        }
    }
}
/// Конструктор `QuotedTag`.
pub fn quoted_tag(tag: &'static str) -> QuotedTag {
    QuotedTag(Tag { tag })
}

/// Комбинатор, игнорирующий пробелы в начале перед применением внутреннего парсера.
#[derive(Debug, Clone, Copy)]
pub struct StripWhitespace<T> {
    pub parser: T,
}
impl<T: Parser> Parser for StripWhitespace<T> {
    type Dest = T::Dest;
    fn parse<'a>(&self, input: &'a str) -> Result<(&'a str, Self::Dest), ()> {
        let trimmed = input.trim_start();
        self.parser
            .parse(trimmed)
            .map(|(remaining, parsed)| (remaining.trim_start(), parsed))
    }
}
/// Конструктор `StripWhitespace`.
pub fn strip_whitespace<T: Parser>(parser: T) -> StripWhitespace<T> {
    StripWhitespace { parser }
}

/// Комбинатор, игнорирующий префикс и суффикс, возвращающий результат внутреннего парсера.
#[derive(Debug, Clone, Copy)]
pub struct Delimited<Prefix, T, Suffix> {
    pub prefix_to_ignore: Prefix,
    pub dest_parser: T,
    pub suffix_to_ignore: Suffix,
}
impl<Prefix, T, Suffix> Parser for Delimited<Prefix, T, Suffix>
where
    Prefix: Parser,
    T: Parser,
    Suffix: Parser,
{
    type Dest = T::Dest;
    fn parse<'a>(&self, input: &'a str) -> Result<(&'a str, Self::Dest), ()> {
        let (remaining, _) = self.prefix_to_ignore.parse(input)?;
        let (remaining, result) = self.dest_parser.parse(remaining)?;
        self.suffix_to_ignore
            .parse(remaining)
            .map(|(remaining, _)| (remaining, result))
    }
}
/// Конструктор `Delimited`.
pub fn delimited<Prefix, T, Suffix>(
    prefix_to_ignore: Prefix,
    dest_parser: T,
    suffix_to_ignore: Suffix,
) -> Delimited<Prefix, T, Suffix>
where
    Prefix: Parser,
    T: Parser,
    Suffix: Parser,
{
    Delimited {
        prefix_to_ignore,
        dest_parser,
        suffix_to_ignore,
    }
}

/// Комбинатор, применяющий функцию отображения к результату внутреннего парсера.
#[derive(Debug, Clone, Copy)]
pub struct Map<T, M> {
    pub parser: T,
    pub map: M,
}
impl<T: Parser, Dest: Sized, M: Fn(T::Dest) -> Dest> Parser for Map<T, M> {
    type Dest = Dest;
    fn parse<'a>(&self, input: &'a str) -> Result<(&'a str, Self::Dest), ()> {
        self.parser
            .parse(input)
            .map(|(remaining, pre_result)| (remaining, (self.map)(pre_result)))
    }
}
/// Конструктор `Map`.
pub fn map<T: Parser, Dest: Sized, M: Fn(T::Dest) -> Dest>(parser: T, map: M) -> Map<T, M> {
    Map { parser, map }
}

/// Комбинатор, игнорирующий префикс и возвращающий результат внутреннего парсера.
#[derive(Debug, Clone, Copy)]
pub struct Preceded<Prefix, T> {
    pub prefix_to_ignore: Prefix,
    pub dest_parser: T,
}
impl<Prefix, T> Parser for Preceded<Prefix, T>
where
    Prefix: Parser,
    T: Parser,
{
    type Dest = T::Dest;
    fn parse<'a>(&self, input: &'a str) -> Result<(&'a str, Self::Dest), ()> {
        let (remaining, _) = self.prefix_to_ignore.parse(input)?;
        self.dest_parser.parse(remaining)
    }
}
/// Конструктор `Preceded`.
pub fn preceded<Prefix, T>(prefix_to_ignore: Prefix, dest_parser: T) -> Preceded<Prefix, T>
where
    Prefix: Parser,
    T: Parser,
{
    Preceded {
        prefix_to_ignore,
        dest_parser,
    }
}

/// Комбинатор, последовательно применяющий два парсера и возвращающий кортеж результатов.
#[derive(Debug, Clone, Copy)]
pub struct All<T> {
    pub parser: T,
}
impl<A0, A1> Parser for All<(A0, A1)>
where
    A0: Parser,
    A1: Parser,
{
    type Dest = (A0::Dest, A1::Dest);
    fn parse<'a>(&self, input: &'a str) -> Result<(&'a str, Self::Dest), ()> {
        let (remaining, a0) = self.parser.0.parse(input)?;
        self.parser
            .1
            .parse(remaining)
            .map(|(remaining, a1)| (remaining, (a0, a1)))
    }
}
/// Конструктор `All` для двух парсеров.
pub fn all2<A0: Parser, A1: Parser>(a0: A0, a1: A1) -> All<(A0, A1)> {
    All { parser: (a0, a1) }
}

/// Комбинатор для пары "ключ": значение, с запятой в конце.
#[derive(Debug, Clone, Copy)]
pub struct KeyValue<T> {
    pub parser: Delimited<
        All<(StripWhitespace<QuotedTag>, StripWhitespace<Tag>)>,
        StripWhitespace<T>,
        StripWhitespace<Tag>,
    >,
}
impl<T: Parser> Parser for KeyValue<T> {
    type Dest = T::Dest;
    fn parse<'a>(&self, input: &'a str) -> Result<(&'a str, Self::Dest), ()> {
        self.parser.parse(input)
    }
}
/// Конструктор `KeyValue`.
pub fn key_value<T: Parser>(key: &'static str, value_parser: T) -> KeyValue<T> {
    KeyValue {
        parser: delimited(
            all2(
                strip_whitespace(quoted_tag(key)),
                strip_whitespace(tag(":")),
            ),
            strip_whitespace(value_parser),
            strip_whitespace(tag(",")),
        ),
    }
}

/// Комбинатор, пробующий парсеры в любом порядке (перестановка).
#[derive(Debug, Clone, Copy)]
pub struct Permutation<T> {
    pub parsers: T,
}
impl<A0, A1> Parser for Permutation<(A0, A1)>
where
    A0: Parser,
    A1: Parser,
{
    type Dest = (A0::Dest, A1::Dest);
    fn parse<'a>(&self, input: &'a str) -> Result<(&'a str, Self::Dest), ()> {
        if let Ok((remaining, a0)) = self.parsers.0.parse(input) {
            return self
                .parsers
                .1
                .parse(remaining)
                .map(|(remaining, a1)| (remaining, (a0, a1)));
        }
        self.parsers.1.parse(input).and_then(|(remaining, a1)| {
            self.parsers
                .0
                .parse(remaining)
                .map(|(remaining, a0)| (remaining, (a0, a1)))
        })
    }
}
/// Конструктор `Permutation` для двух парсеров.
pub fn permutation2<A0: Parser, A1: Parser>(a0: A0, a1: A1) -> Permutation<(A0, A1)> {
    Permutation { parsers: (a0, a1) }
}

impl<A0, A1, A2> Parser for Permutation<(A0, A1, A2)>
where
    A0: Parser,
    A1: Parser,
    A2: Parser,
{
    type Dest = (A0::Dest, A1::Dest, A2::Dest);
    fn parse<'a>(&self, input: &'a str) -> Result<(&'a str, Self::Dest), ()> {
        if let Ok((remaining, a0)) = self.parsers.0.parse(input) {
            if let Ok((remaining, a1)) = self.parsers.1.parse(remaining) {
                return self
                    .parsers
                    .2
                    .parse(remaining)
                    .map(|(remaining, a2)| (remaining, (a0, a1, a2)));
            }
            if let Ok((remaining, a2)) = self.parsers.2.parse(remaining) {
                return self
                    .parsers
                    .1
                    .parse(remaining)
                    .map(|(remaining, a1)| (remaining, (a0, a1, a2)));
            }
            return Err(());
        }
        if let Ok((remaining, a1)) = self.parsers.1.parse(input) {
            if let Ok((remaining, a0)) = self.parsers.0.parse(remaining) {
                return self
                    .parsers
                    .2
                    .parse(remaining)
                    .map(|(remaining, a2)| (remaining, (a0, a1, a2)));
            }
            if let Ok((remaining, a2)) = self.parsers.2.parse(remaining) {
                return self
                    .parsers
                    .0
                    .parse(remaining)
                    .map(|(remaining, a0)| (remaining, (a0, a1, a2)));
            }
            return Err(());
        }
        if let Ok((remaining, a2)) = self.parsers.2.parse(input) {
            if let Ok((remaining, a0)) = self.parsers.0.parse(remaining) {
                return self
                    .parsers
                    .1
                    .parse(remaining)
                    .map(|(remaining, a1)| (remaining, (a0, a1, a2)));
            }
            if let Ok((remaining, a1)) = self.parsers.1.parse(remaining) {
                return self
                    .parsers
                    .0
                    .parse(remaining)
                    .map(|(remaining, a0)| (remaining, (a0, a1, a2)));
            }
        }
        Err(())
    }
}
/// Конструктор `Permutation` для трёх парсеров.
pub fn permutation3<A0: Parser, A1: Parser, A2: Parser>(
    a0: A0,
    a1: A1,
    a2: A2,
) -> Permutation<(A0, A1, A2)> {
    Permutation {
        parsers: (a0, a1, a2),
    }
}

/// Комбинатор для парсинга списка элементов, разделённых запятыми, в квадратных скобках.
#[derive(Debug, Clone, Copy)]
pub struct List<T> {
    pub parser: T,
}
impl<T: Parser> Parser for List<T> {
    type Dest = Vec<T::Dest>;
    fn parse<'a>(&self, input: &'a str) -> Result<(&'a str, Self::Dest), ()> {
        let mut remaining = input.trim_start().strip_prefix('[').ok_or(())?.trim_start();
        let mut result = Vec::new();
        loop {
            if let Some(rem) = remaining.strip_prefix(']') {
                return Ok((rem.trim_start(), result));
            }
            let (new_remaining, item) = self.parser.parse(remaining)?;
            remaining = new_remaining
                .trim_start()
                .strip_prefix(',')
                .ok_or(())?
                .trim_start();
            result.push(item);
        }
    }
}
/// Конструктор `List`.
pub fn list<T: Parser>(parser: T) -> List<T> {
    List { parser }
}

/// Комбинатор выбора (alt) – пробует парсеры по порядку и возвращает результат первого успешного.
#[derive(Debug, Clone, Copy)]
pub struct Alt<T> {
    pub parser: T,
}
impl<A0, A1, Dest> Parser for Alt<(A0, A1)>
where
    A0: Parser<Dest = Dest>,
    A1: Parser<Dest = Dest>,
{
    type Dest = Dest;
    fn parse<'a>(&self, input: &'a str) -> Result<(&'a str, Self::Dest), ()> {
        self.parser
            .0
            .parse(input)
            .or_else(|_| self.parser.1.parse(input))
    }
}
/// Конструктор `Alt` для двух парсеров.
pub fn alt2<Dest, A0: Parser<Dest = Dest>, A1: Parser<Dest = Dest>>(
    a0: A0,
    a1: A1,
) -> Alt<(A0, A1)> {
    Alt {
        parser: (a0, a1),
    }
}
impl<A0, A1, A2, Dest> Parser for Alt<(A0, A1, A2)>
where
    A0: Parser<Dest = Dest>,
    A1: Parser<Dest = Dest>,
    A2: Parser<Dest = Dest>,
{
    type Dest = Dest;
    fn parse<'a>(&self, input: &'a str) -> Result<(&'a str, Self::Dest), ()> {
        self.parser
            .0
            .parse(input)
            .or_else(|_| self.parser.1.parse(input))
            .or_else(|_| self.parser.2.parse(input))
    }
}
/// Конструктор `Alt` для трёх парсеров.
pub fn alt3<Dest, A0: Parser<Dest = Dest>, A1: Parser<Dest = Dest>, A2: Parser<Dest = Dest>>(
    a0: A0,
    a1: A1,
    a2: A2,
) -> Alt<(A0, A1, A2)> {
    Alt {
        parser: (a0, a1, a2),
    }
}
impl<A0, A1, A2, A3, Dest> Parser for Alt<(A0, A1, A2, A3)>
where
    A0: Parser<Dest = Dest>,
    A1: Parser<Dest = Dest>,
    A2: Parser<Dest = Dest>,
    A3: Parser<Dest = Dest>,
{
    type Dest = Dest;
    fn parse<'a>(&self, input: &'a str) -> Result<(&'a str, Self::Dest), ()> {
        self.parser
            .0
            .parse(input)
            .or_else(|_| self.parser.1.parse(input))
            .or_else(|_| self.parser.2.parse(input))
            .or_else(|_| self.parser.3.parse(input))
    }
}
/// Конструктор `Alt` для четырёх парсеров.
pub fn alt4<
    Dest,
    A0: Parser<Dest = Dest>,
    A1: Parser<Dest = Dest>,
    A2: Parser<Dest = Dest>,
    A3: Parser<Dest = Dest>,
>(
    a0: A0,
    a1: A1,
    a2: A2,
    a3: A3,
) -> Alt<(A0, A1, A2, A3)> {
    Alt {
        parser: (a0, a1, a2, a3),
    }
}
impl<A0, A1, A2, A3, A4, A5, A6, A7, Dest> Parser for Alt<(A0, A1, A2, A3, A4, A5, A6, A7)>
where
    A0: Parser<Dest = Dest>,
    A1: Parser<Dest = Dest>,
    A2: Parser<Dest = Dest>,
    A3: Parser<Dest = Dest>,
    A4: Parser<Dest = Dest>,
    A5: Parser<Dest = Dest>,
    A6: Parser<Dest = Dest>,
    A7: Parser<Dest = Dest>,
{
    type Dest = Dest;
    fn parse<'a>(&self, input: &'a str) -> Result<(&'a str, Self::Dest), ()> {
        self.parser
            .0
            .parse(input)
            .or_else(|_| self.parser.1.parse(input))
            .or_else(|_| self.parser.2.parse(input))
            .or_else(|_| self.parser.3.parse(input))
            .or_else(|_| self.parser.4.parse(input))
            .or_else(|_| self.parser.5.parse(input))
            .or_else(|_| self.parser.6.parse(input))
            .or_else(|_| self.parser.7.parse(input))
    }
}
/// Конструктор `Alt` для восьми парсеров.
pub fn alt8<
    Dest,
    A0: Parser<Dest = Dest>,
    A1: Parser<Dest = Dest>,
    A2: Parser<Dest = Dest>,
    A3: Parser<Dest = Dest>,
    A4: Parser<Dest = Dest>,
    A5: Parser<Dest = Dest>,
    A6: Parser<Dest = Dest>,
    A7: Parser<Dest = Dest>,
>(
    a0: A0,
    a1: A1,
    a2: A2,
    a3: A3,
    a4: A4,
    a5: A5,
    a6: A6,
    a7: A7,
) -> Alt<(A0, A1, A2, A3, A4, A5, A6, A7)> {
    Alt {
        parser: (a0, a1, a2, a3, a4, a5, a6, a7),
    }
}

/// Комбинатор, применяющий внутренний парсер ровно `count` раз и возвращающий вектор результатов.
#[derive(Debug, Clone, Copy)]
pub struct Take<T> {
    pub count: usize,
    pub parser: T,
}
impl<T: Parser> Parser for Take<T> {
    type Dest = Vec<T::Dest>;
    fn parse<'a>(&self, input: &'a str) -> Result<(&'a str, Self::Dest), ()> {
        let mut remaining = input;
        let mut result = Vec::with_capacity(self.count);
        for _ in 0..self.count {
            let (new_remaining, item) = self.parser.parse(remaining)?;
            result.push(item);
            remaining = new_remaining;
        }
        Ok((remaining, result))
    }
}
/// Конструктор `Take`.
pub fn take<T: Parser>(count: usize, parser: T) -> Take<T> {
    Take { count, parser }
}
