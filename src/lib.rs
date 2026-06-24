pub mod parse;
use parse::parse_log_line;
use parse::types::{AppLogJournalKind, AppLogKind, LogKind, LogLine, SystemLogKind};
use std::io::BufRead;
use std::num::NonZeroU32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadMode {
    All,
    Errors,
    Exchanges,
}

pub fn read_log(
    reader: impl BufRead,
    mode: ReadMode,
    request_ids: Vec<NonZeroU32>,
) -> Result<Vec<LogLine>, &'static str> {
    let logs = reader
        .lines()
        .filter_map(|line_res| {
            line_res.ok().and_then(|line| {
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    None
                } else {
                    parse_log_line(trimmed).ok().map(|(_, log)| log)
                }
            })
        })
        .filter(|log| request_ids.is_empty() || request_ids.contains(&log.request_id))
        .filter(|log| match mode {
            ReadMode::All => true,
            ReadMode::Errors => matches!(
                &log.kind,
                LogKind::System(SystemLogKind::Error(_)) | LogKind::App(AppLogKind::Error(_))
            ),
            ReadMode::Exchanges => matches!(
                &log.kind,
                LogKind::App(AppLogKind::Journal(
                    AppLogJournalKind::BuyAsset(_)
                        | AppLogJournalKind::SellAsset(_)
                        | AppLogJournalKind::CreateUser { .. }
                        | AppLogJournalKind::RegisterAsset { .. }
                        | AppLogJournalKind::DepositCash(_)
                        | AppLogJournalKind::WithdrawCash(_)
                ))
            ),
        });

    Ok(logs.collect())
}

#[cfg(test)]
mod test {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn test_all() {
        let source1 = "System::Error NetworkError \"url unknown\" requestid=1";
        let reader1 = Cursor::new(source1.as_bytes());
        let logs1 = read_log(reader1, ReadMode::All, vec![]).unwrap();
        assert_eq!(logs1.len(), 1);

        let source = include_str!("../example.log");
        let reader = Cursor::new(source.as_bytes());
        let all_parsed = read_log(reader, ReadMode::All, vec![]).unwrap();
        println!("all parsed:");
        all_parsed.iter().for_each(|p| println!("  {:?}", p));

        let expected = source.lines().filter(|l| !l.trim().is_empty()).count();
        assert_eq!(all_parsed.len(), expected);
    }
}
