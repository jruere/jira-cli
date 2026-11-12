use jira_cli::repo;
use jira_cli::ui;

fn main() -> Result<(), String> {
    let repo = match repo::EpicRepository::new("/tmp/db.json".to_string()) {
        Err(e) => return Err(format!("Failed to open repository: {:?}", e)),
        Ok(repo) => repo,
    };
    let mut curr_page: Box<dyn ui::Page> = ui::new(repo);

    loop {
        match curr_page.draw() {
            Err(e) => return Err(format!("Repository error: {:?}", e)),
            Ok(drawn) => println!("{}", drawn),
        };

        let input = "q";

        curr_page = match curr_page.handle_input(input) {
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
