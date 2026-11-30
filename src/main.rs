use std::io::Write;
use std::path::Path;

use jira_cli::repo;
use jira_cli::ui;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let repo = repo::EpicRepository::new(Path::new("/tmp/db.json"))?;
    let mut curr_page: Box<dyn ui::Page> = ui::new(repo);
    let mut input = String::new();

    loop {
        print!("{}", curr_page.draw()?);
        std::io::stdout().flush()?;

        input.clear();
        if 0 == std::io::stdin().read_line(&mut input)? {
            // This happens on EOF.
            println!("No more input.");
            break Ok(());
        }

        curr_page = match curr_page.handle_input(input.trim()) {
            Err((curr_page, err_msg)) => {
                println!("{}", err_msg);
                curr_page
            }
            Ok(None) => {
                println!("OK, bye!");
                break Ok(());
            }
            Ok(Some(next_page)) => next_page,
        };
    }
}
