use jira_cli::models::{Epic, EpicError};
use jira_cli::models::{Story, StoryStatus};

fn main() -> Result<(), EpicError> {
    let mut epic = Epic::new("an epic".to_owned());
    let story = Story {
        description: "a story".to_owned(),
        status: StoryStatus::Open,
        assignee: "John".to_owned(),
    };

    epic.add_story(story)?;

    println!("Epic: {:?}", epic);

    Ok(())
}
