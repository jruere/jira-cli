use jira_cli::repo;
use jira_cli::ui::Pages;

fn main() -> Result<(), repo::EpicRepositoryError> {
    let repo = repo::EpicRepository::new("/tmp/db.json".to_string())?;
    let pages = Pages::new(repo);

    println!("{}", pages.draw_page());

    Ok(())
}
