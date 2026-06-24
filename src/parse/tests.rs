use super::*;
use std::env;
use std::num::NonZeroU32;
use std::sync::OnceLock;

/// Загружает значение переменной окружения из `.env` или возвращает значение по умолчанию.
///
/// # Аргументы
/// * `key` — имя переменной окружения.
/// * `default` — значение по умолчанию, если переменная не установлена.
///
/// # Возвращает
/// Строку со значением переменной или `default`.
fn env_path(key: &str, default: &str) -> String {
    dotenvy::dotenv().ok();
    env::var(key).unwrap_or_else(|_| default.to_string())
}

/// Читает hex-строку из файла и преобразует её в массив байт фиксированного размера.
///
/// Файл должен содержать только шестнадцатеричные символы (0–9, A–F, a–f)
/// без разделителей (например, переводы строк удаляются). Общая длина строки
/// должна быть ровно `N * 2` символов.
///
/// # Args
/// * `path` — путь к файлу с hex-строкой.
///
/// # Returns
/// Массив байт длины `N`.
///
/// # Panics
/// Паникует, если:
/// * Файл не удаётся прочитать.
/// * Содержимое не является корректной hex-строкой.
/// * Количество полученных байт не совпадает с `N`.
///
/// # Example
/// ```
/// # use analysis::parse::tests::load_hex_bytes;
/// let bytes: [u8; 4] = load_hex_bytes("test_data/sample_hex.txt");
/// assert_eq!(bytes, [0xde, 0xad, 0xbe, 0xef]);
/// ```
fn load_hex_bytes<const N: usize>(path: &str) -> [u8; N] {
    let hex_str = std::fs::read_to_string(path).expect("Не удалось прочитать hex-файл");
    let hex_str = hex_str.trim();
    let bytes: Vec<u8> = (0..hex_str.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex_str[i..i + 2], 16).expect("Неверный hex"))
        .collect();
    bytes.try_into().map_err(|_| "несоответствие длины").unwrap()
}

/// Глобальный кеш для тестовых данных аутентификации.
///
/// Хранит кортеж `([u8; 1024], String)`, чтобы избежать повторного чтения файлов.
static AUTH_DATA_CELL: OnceLock<([u8; 1024], String)> = OnceLock::new();

/// Возвращает ссылку на закешированные тестовые данные аутентификации.
///
/// Данные читаются из файлов, пути которых задаются переменными окружения
/// `AUTH_BYTES_HEX_PATH` и `CONNECT_STR_PATH` (по умолчанию
/// `test_data/auth_hex.txt` и `test_data/connect_str.txt`).
/// Файлы читаются только один раз при первом вызове.
///
/// # Returns
/// Статическую ссылку на кортеж `(auth_bytes, connect_str)`.
///
/// # Panics
/// Паникует, если не удаётся прочитать требуемые файлы.
fn get_auth_test_data() -> &'static ([u8; 1024], String) {
    AUTH_DATA_CELL.get_or_init(|| {
        let auth_hex_path = env_path("AUTH_BYTES_HEX_PATH", "test_data/auth_hex.txt");
        let connect_str_path = env_path("CONNECT_STR_PATH", "test_data/connect_str.txt");
        let auth_bytes: [u8; 1024] = load_hex_bytes(&auth_hex_path);
        let connect_str = std::fs::read_to_string(&connect_str_path).expect("Не удалось прочитать строку подключения");
        (auth_bytes, connect_str)
    })
}

#[test]
fn test_u32() {
    assert_eq!(primitive_parsers::U32.parse("411"), Ok(("", NonZeroU32::new(411).unwrap())));
    assert_eq!(primitive_parsers::U32.parse("411ab"), Ok(("ab", NonZeroU32::new(411).unwrap())));
    assert_eq!(primitive_parsers::U32.parse(""), Err(()));
    assert_eq!(primitive_parsers::U32.parse("-3"), Err(()));
    assert_eq!(primitive_parsers::U32.parse("0x03"), Ok(("", NonZeroU32::new(0x3).unwrap())));
    assert_eq!(primitive_parsers::U32.parse("0x03abg"), Ok(("g", NonZeroU32::new(0x3ab).unwrap())));
    assert_eq!(primitive_parsers::U32.parse("0x"), Err(()));
}

#[test]
fn test_do_unquote_non_escaped() {
    assert_eq!(do_unquote_non_escaped(r#""411""#), Ok(("", "411".into())));
    assert_eq!(do_unquote_non_escaped(r#" "411""#), Err(()));
    assert_eq!(do_unquote_non_escaped(r#"411"#), Err(()));
}

#[test]
fn test_unquote() {
    assert_eq!(Unquote.parse(r#""411""#), Ok(("", "411".into())));
    assert_eq!(Unquote.parse(r#" "411""#), Err(()));
    assert_eq!(Unquote.parse(r#"411"#), Err(()));
    assert_eq!(Unquote.parse(r#""ni\\c\"e""#), Ok(("", r#"ni\c"e"#.into())));
}

#[test]
fn test_tag() {
    assert_eq!(tag("key=").parse("key=value"), Ok(("value", ())));
    assert_eq!(tag("key=").parse("key:value"), Err(()));
}

#[test]
fn test_quoted_tag() {
    assert_eq!(quoted_tag("key").parse(r#""key"=value"#), Ok(("=value", ())));
    assert_eq!(quoted_tag("key").parse(r#""key:"value"#), Err(()));
    assert_eq!(quoted_tag("key").parse(r#"key=value"#), Err(()));
}

#[test]
fn test_strip_whitespace() {
    assert_eq!(strip_whitespace(tag("hello")).parse(" hello world"), Ok(("world", ())));
    assert_eq!(strip_whitespace(tag("hello")).parse("hello"), Ok(("", ())));
    assert_eq!(strip_whitespace(primitive_parsers::U32).parse(" 42 answer"), Ok(("answer", NonZeroU32::new(42).unwrap())));
}

#[test]
fn test_delimited() {
    assert_eq!(delimited(tag("["), primitive_parsers::U32, tag("]")).parse("[0x32]"), Ok(("", NonZeroU32::new(0x32).unwrap())));
    assert_eq!(delimited(tag("["), primitive_parsers::U32, tag("]")).parse("[0x32] nice"), Ok((" nice", NonZeroU32::new(0x32).unwrap())));
    assert_eq!(delimited(tag("["), primitive_parsers::U32, tag("]")).parse("0x32]"), Err(()));
    assert_eq!(delimited(tag("["), primitive_parsers::U32, tag("]")).parse("[0x32"), Err(()));
}

#[test]
fn test_key_value() {
    assert_eq!(key_value("key", primitive_parsers::U32).parse(r#""key":32,"#), Ok(("", NonZeroU32::new(32).unwrap())));
    assert_eq!(key_value("key", primitive_parsers::U32).parse(r#"key:32,"#), Err(()));
    assert_eq!(key_value("key", primitive_parsers::U32).parse(r#""key":32"#), Err(()));
    assert_eq!(key_value("key", primitive_parsers::U32).parse(r#" "key" : 32 , nice"#), Ok(("nice", NonZeroU32::new(32).unwrap())));
}

#[test]
fn test_list() {
    assert_eq!(
        list(primitive_parsers::U32).parse("[1,2,3,4,]"),
        Ok(("", vec![NonZeroU32::new(1).unwrap(), NonZeroU32::new(2).unwrap(), NonZeroU32::new(3).unwrap(), NonZeroU32::new(4).unwrap()]))
    );
    assert_eq!(
        list(primitive_parsers::U32).parse(" [ 1 , 2 , 3 , 4 , ] nice"),
        Ok(("nice", vec![NonZeroU32::new(1).unwrap(), NonZeroU32::new(2).unwrap(), NonZeroU32::new(3).unwrap(), NonZeroU32::new(4).unwrap()]))
    );
    assert_eq!(list(primitive_parsers::U32).parse("1,2,3,4,"), Err(()));
    assert_eq!(list(primitive_parsers::U32).parse("[]"), Ok(("", vec![])));
}

#[test]
fn test_authdata() {
    // Проверяем, что парсер принимает hex-строку из файла
    let hex_str = std::fs::read_to_string(env_path("AUTH_BYTES_HEX_PATH", "test_data/auth_hex.txt"))
        .expect("Failed to read hex file");
    let hex_str = hex_str.trim();
    let res = AuthData::parser().parse(hex_str);
    assert!(res.is_ok());
    assert_eq!(res.unwrap().0.len(), 0);
}

#[test]
fn test_asset_dsc() {
    // Дополнительная проверка all2 + strip_whitespace, как в оригинале
    assert_eq!(
        all2(strip_whitespace(tag("AssetDsc")), strip_whitespace(tag("{"))).parse(" AssetDsc { "),
        Ok(("", ((), ())))
    );

    assert_eq!(
        AssetDsc::parser().parse(r#"AssetDsc{"id":"usd","dsc":"USA dollar",}"#),
        Ok(("", AssetDsc { id: "usd".into(), dsc: "USA dollar".into() }))
    );
    assert_eq!(
        AssetDsc::parser().parse(r#" AssetDsc { "id" : "usd" , "dsc" : "USA dollar" , } "#),
        Ok(("", AssetDsc { id: "usd".into(), dsc: "USA dollar".into() }))
    );
    assert_eq!(
        AssetDsc::parser().parse(r#" AssetDsc { "id" : "usd" , "dsc" : "USA dollar" , } nice "#),
        Ok(("nice ", AssetDsc { id: "usd".into(), dsc: "USA dollar".into() }))
    );
    // перестановка полей
    assert_eq!(
        AssetDsc::parser().parse(r#"AssetDsc{"dsc":"USA dollar","id":"usd",}"#),
        Ok(("", AssetDsc { id: "usd".into(), dsc: "USA dollar".into() }))
    );
}

#[test]
fn test_backet() {
    assert_eq!(
        Backet::parser().parse(r#"Backet{"asset_id":"usd","count":42,}"#),
        Ok(("", Backet { asset_id: "usd".into(), count: NonZeroU32::new(42).unwrap() }))
    );
    // перестановка полей
    assert_eq!(
        Backet::parser().parse(r#"Backet{"count":42,"asset_id":"usd",}"#),
        Ok(("", Backet { asset_id: "usd".into(), count: NonZeroU32::new(42).unwrap() }))
    );
}

#[test]
fn test_log_kind() {
    // Проверка внутреннего комбинатора для NetworkError
    assert_eq!(
        preceded(strip_whitespace(tag("NetworkError")), strip_whitespace(unquote()))
            .parse(r#"NetworkError "url unknown""#),
        Ok(("", "url unknown".into()))
    );

    // System::Error NetworkError
    assert_eq!(
        LogKind::parser().parse(r#"System::Error NetworkError "url unknown""#),
        Ok(("", LogKind::System(SystemLogKind::Error(SystemLogErrorKind::NetworkError("url unknown".into())))))
    );

    // App::Trace Connect (большой hex)
    let (auth_bytes, connect_str) = get_auth_test_data();

    assert_eq!(
        LogKind::parser().parse(&format!("App::Trace Connect {}", connect_str)),
        Ok(("", LogKind::App(AppLogKind::Trace(AppLogTraceKind::Connect(AuthData(Box::new(*auth_bytes)))))))
    );

    // App::Journal CreateUser
    assert_eq!(
        LogKind::parser().parse(r#"App::Journal CreateUser {"user_id": "Steeve", "authorized_capital": 10000,}"#),
        Ok(("", LogKind::App(AppLogKind::Journal(AppLogJournalKind::CreateUser { user_id: "Steeve".into(), authorized_capital: NonZeroU32::new(10000).unwrap() }))))
    );
    // DeleteUser
    assert_eq!(
        LogKind::parser().parse(r#"App::Journal DeleteUser {"user_id": "Steeve",}"#),
        Ok(("", LogKind::App(AppLogKind::Journal(AppLogJournalKind::DeleteUser { user_id: "Steeve".into() }))))
    );
    // RegisterAsset
    assert_eq!(
        LogKind::parser().parse(r#"App::Journal RegisterAsset {"asset_id": "bayc", "liquidity": 100000000, "user_id": "Steeve",}"#),
        Ok(("", LogKind::App(AppLogKind::Journal(AppLogJournalKind::RegisterAsset { asset_id: "bayc".into(), user_id: "Steeve".into(), liquidity: NonZeroU32::new(100_000_000).unwrap() }))))
    );
    // DepositCash
    assert_eq!(
        LogKind::parser().parse(r#"App::Journal DepositCash UserCash{"user_id": "Steeve", "count": 10,}"#),
        Ok(("", LogKind::App(AppLogKind::Journal(AppLogJournalKind::DepositCash(UserCash { user_id: "Steeve".into(), count: NonZeroU32::new(10).unwrap() })))))
    );
    // BuyAsset
    assert_eq!(
        LogKind::parser().parse(r#"App::Journal BuyAsset UserBacket{"user_id": "Steeve", "backet": Backet{"asset_id":"bayc","count":1,},}"#),
        Ok(("", LogKind::App(AppLogKind::Journal(AppLogJournalKind::BuyAsset(UserBacket { user_id: "Steeve".into(), backet: Backet { asset_id: "bayc".into(), count: NonZeroU32::new(1).unwrap() } })))))
    );
}
