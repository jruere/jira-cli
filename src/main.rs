use std::io::Write;
use std::path::Path;

use jira_cli::repo;
use jira_cli::ui;

fn main() -> Result<(), String> {
    let repo = match repo::EpicRepository::new(Path::new("/tmp/db.json")) {
        Err(e) => return Err(format!("Failed to open repository: {:?}", e)),
        Ok(repo) => repo,
    };
    let mut curr_page: Box<dyn ui::Page> = ui::new(repo);
    let mut input = String::new();

    loop {
        match curr_page.draw() {
            Err(e) => return Err(format!("Repository error: {:?}", e)),
            Ok(drawn) => {
                print!("{}", drawn);
                std::io::stdout().flush().map_err(|e| format!("Failed to flush stdout?? Error: {}", e))?;
            },
        };

        input.clear();
        std::io::stdin().read_line(&mut input).map_err(|e| format!("Failed to read user input: {:?}", e))?;

        let (next_page_maybe, res) = curr_page.handle_input(input.trim());
        if let Err(e) = res {
            println!("{}\n", e);
        }
        curr_page = match next_page_maybe {
            None => {
                println!("OK, bye!");
                break Ok(());
            }
            Some(next_page) => next_page,
        };
    }
}
