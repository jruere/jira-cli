use std::rc::Rc;

use jira_cli::models::{Epic, EpicError};
use jira_cli::models::{Story, StoryStatus};

fn main() -> Result<(), EpicError> {
    let epic = Epic::new_rc("an epic".to_owned());
    let story = Story {
        epic: Rc::downgrade(&epic),
        description: "a story".to_owned(),
        status: StoryStatus::Open,
        assignee: "John".to_owned(),
    };

    epic.borrow_mut().add_story(story)?;

    println!("Epic: {:?}", epic.borrow());

    Ok(())
}
