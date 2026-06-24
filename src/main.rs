use analysis::{self, ReadMode};

fn main() {
    println!("Placeholder для экспериментов с cli");

    let parsing_demo =
        r#"[UserBackets{"user_id":"Bob","backets":[Backet{"asset_id":"milk","count":3,},],},]"#;
    let announcements =
        analysis::parse::just_parse::<analysis::parse::Announcements>(parsing_demo).unwrap();
    println!("demo-parsed: {:?}", announcements);

    let args: Vec<String> = std::env::args().collect();
    let filename = &args[1];
    println!(
        "Trying opening file '{}' from directory '{}'",
        filename,
        std::env::current_dir().unwrap().to_string_lossy()
    );
    let file = std::fs::File::open(filename).expect("Failed to open file");
    let reader = std::io::BufReader::new(file);

    match analysis::read_log(reader, ReadMode::All, vec![]) {
        Ok(logs) => {
            println!("got logs:");
            for log in logs {
                println!("  {:?}", log);
            }
        }
        Err(e) => eprintln!("Error reading log: {}", e),
    }
}
