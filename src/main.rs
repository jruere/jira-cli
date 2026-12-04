use std::io::Write;
use std::path::Path;

use jira_cli::repo;
use jira_cli::ui;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let repo = repo::EpicRepository::new(Path::new("/tmp/db.json"))?;
    let mut ui = ui::Ui::new(repo);
    let mut input = String::new();

    loop {
        print!("{}", ui.draw()?);
        std::io::stdout().flush()?; // draw() doesn't always end with newline.

        input.clear();
        if 0 == std::io::stdin().read_line(&mut input)? {
            // This happens on EOF.
            println!("No more input.");
            break Ok(());
        }

        ui = match ui.handle_input(input.trim()) {
            Err(b) => match *b {
                (Some(ui), err) => {
                    println!("{}", err);
                    ui
                }
                (None, err) => break Err(err),
            },
            Ok(None) => {
                println!("OK, bye!");
                break Ok(());
            }
            Ok(Some(ui)) => ui,
        };
    }
}
