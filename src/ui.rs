use std::error::Error;

use crate::models;
use crate::page_helpers::{Row, calculate_column_widths, draw_table};
use crate::repo;

const VIEWPORT_WIDTH: u8 = 70; // TODO Detect.

const COLUMN_EPIC_ID: &str = "Id";
const COLUMN_EPIC_STORY_COUNT: &str = "Story #";
const COLUMN_EPIC_STATUS: &str = "Status";
const COLUMN_EPIC_DESC: &str = "Description";
const EPIC_HEADER: [&str; 4] = [
    COLUMN_EPIC_ID,
    COLUMN_EPIC_DESC,
    COLUMN_EPIC_STORY_COUNT,
    COLUMN_EPIC_STATUS,
];

const STORY_COLUMN_DESC: &str = "Description";
const STORY_COLUMN_STATUS: &str = "Status";
const STORY_COLUMN_ASSIGNEE: &str = "Assignee";
const STORY_HEADER: [&str; 3] = [
    STORY_COLUMN_DESC,
    STORY_COLUMN_STATUS,
    STORY_COLUMN_ASSIGNEE,
];

type OptionalPage = Option<Box<dyn Page>>;
type HandleInputResult = Result<OptionalPage, (Box<dyn Page>, String)>;

#[must_use]
pub trait Page {
    // TODO Try passing the Repository instead of owning it.
    /**
     * Renders the page to a string. It will contain a list of actions users
     * can take (ex: navigate to epic detail page, create story, delete
     * epic, etc.)
     *
     * # Errors
     *
     * Returns Err for fatal errors, but help debug and allow cleanup.
     */
    fn draw(&self) -> Result<String, Box<dyn Error>>;

    /**
     * Handles user input, producing the next Page.
     *
     * # Errors
     *
     * On error, the current page and an error message are returned. It's necessary to return
     * the current page, as it's moved.
     */
    fn handle_input(
        /*
         * `self` being `Box<Self>` is an abomination, but it's what enables this pattern
         * (type-state) as it's not possible to deref a Box with something declared as "dyn Trait"
         * (since the type is unknown, Box is what actually holds the reference to which vtable
         * to use).
         * Once inside the method of the implementation, the concrete type is obvious (Self).
         *
         * An alternative is to use enum variants for the states, and expose them. This is OK
         * when states need to be public.
         */
        self: Box<Self>,
        input: &str,
    ) -> HandleInputResult;
}

/***
 * Module entry point.
 */
pub fn new(repo: repo::EpicRepository) -> Box<dyn Page> {
    Box::new(MainPage { repo })
}

struct MainPage {
    repo: repo::EpicRepository,
}

impl Page for MainPage {
    fn draw(&self) -> Result<String, Box<dyn Error>> {
        let epic_rows: Vec<Row<4>> = self.repo.iter().map(Row::from).collect();
        let mut buff = draw_table(
            "EPICS",
            &calculate_column_widths(VIEWPORT_WIDTH, &EPIC_HEADER, &epic_rows)?,
            &EPIC_HEADER.into(),
            &epic_rows,
        );
        buff.push_str("\n\t[q] quit | [c] create epic | [:id:] navigate to epic\n");

        Ok(buff)
    }

    fn handle_input(mut self: Box<Self>, input: &str) -> HandleInputResult {
        match input.trim() {
            "c" => Ok(Some(Box::new(PromptPage {
                prompt: "\nEnter epic description: ".to_owned(),
                create_return_page: Box::new(|epic_desc_maybe| match epic_desc_maybe {
                    None => Err((self, "User aborted.".to_owned())),
                    Some(epic_desc) => match self.repo.insert(models::Epic::new(epic_desc)) {
                        Err(e) => panic!("Failed to insert new epic ({:?}).", e),
                        Ok(..) => Ok(Some(self)),
                    },
                }),
            }))),
            "q" => match self.repo.save() {
                Err(e) => panic!("Failed to save changes! Error: {:?}", e), // TODO Return err, and don't quit.
                Ok(()) => Ok(None),
            },
            epic_id_maybe => match epic_id_maybe.parse::<models::Id>() {
                Err(..) => Err((self, "Epic ID must be a number.".to_owned())),
                Ok(epic_id) => match self.repo.lookup(&epic_id) {
                    Err(e) => panic!("Error loading epic which was just saved. Error: {:?}", e),
                    Ok(None) => panic!("Epic just saved was not found."),
                    // Only need a reference, but then the EpicRepository cannot be moved.
                    // The borrow checker is pretty blunt, failing for all branches.
                    Ok(Some(epic)) => Ok(Some(Box::new(EpicDetailsPage {
                        repo: self.repo,
                        epic,
                    }))),
                },
            },
        }
    }
}

struct EpicDetailsPage {
    repo: repo::EpicRepository,
    epic: models::Epic<models::WithId>,
}

impl Page for EpicDetailsPage {
    fn draw(&self) -> Result<String, Box<dyn Error>> {
        let epic_rows = [(&self.epic).into()];
        let mut buff = draw_table(
            "EPIC",
            &calculate_column_widths(VIEWPORT_WIDTH, &EPIC_HEADER, &epic_rows)?,
            &EPIC_HEADER.into(),
            &epic_rows,
        );

        buff += "\n\n";

        let story_rows: Vec<Row<3>> = self.epic.iter_stories().map(Row::from).collect();
        let stories_table = draw_table(
            "Stories",
            &calculate_column_widths(VIEWPORT_WIDTH, &STORY_HEADER, &story_rows)?,
            &STORY_HEADER.into(),
            &story_rows,
        );
        buff += &stories_table;

        buff += "\n\n\t[p] previous | [u] update epic | [d] delete epic | [c] create story | [:pos:] navigate to story\n\n";

        Ok(buff)
    }

    fn handle_input(mut self: Box<Self>, input: &str) -> HandleInputResult {
        match input.trim() {
            "p" => Ok(Some(Box::new(MainPage { repo: self.repo }))),
            "u" => Ok(Some(Box::new(PromptPage {
                prompt: "New epic description (empty keeps previous): ".to_owned(),
                create_return_page: Box::new(|desc_maybe| {
                    if let Some(desc) = desc_maybe {
                        self.epic.description = desc;
                        let id = self
                            .repo
                            .update(self.epic)
                            .expect("Failed to insert new epic.");
                        self.epic = match self.repo.lookup(&id) {
                            Err(e) => panic!("Error looking up epic just added. Error: {:?}", e),
                            Ok(None) => panic!("Not found epic just added."),
                            Ok(Some(epic)) => epic,
                        };
                    }

                    Ok(Some(self))
                }),
            }))),
            "d" => {
                self.repo.drop(self.epic);
                Ok(Some(Box::new(MainPage { repo: self.repo })))
            }
            "c" => Ok(Some(Box::new(PromptPage {
                prompt: "Story description: ".to_owned(),
                create_return_page: Box::new(move |story_desc_maybe| match story_desc_maybe {
                    None => Err((self, "User aborted.".to_owned())),
                    Some(story_desc) => Ok(Some(Box::new(PromptPage {
                        prompt: "Enter assignee: ".to_owned(),
                        create_return_page: Box::new(|assignee_maybe| {
                            let new_story = models::Story {
                                description: story_desc,
                                status: models::StoryStatus::Open,
                                assignee: assignee_maybe,
                            };
                            self.epic
                                .add_story(new_story)
                                .expect("Failed to add Story to Epic.");
                            let id = self
                                .repo
                                .update(self.epic)
                                .expect("Failed to add updated Epic.");
                            self.epic = match self.repo.lookup(&id) {
                                Err(e) => panic!("Failed to load saved Epic? Reason: {:?}", e),
                                Ok(None) => panic!("Saved Epic not present?"),
                                Ok(Some(epic)) => epic,
                            };

                            Ok(Some(self))
                        }),
                    }))),
                }),
            }))),
            pos_s => match pos_s.parse::<u8>() {
                Err(_) => Err((self, "Position must be numeric".to_owned())),
                Ok(pos) => {
                    let pos = pos as usize;
                    if pos > self.epic.iter_stories().count() || pos == 0 {
                        Err((self, "The position (base 1) is invalid.\n\n".to_owned()))
                    } else {
                        Ok(Some(Box::new(StoryDetailsPage {
                            repo: self.repo,
                            epic: self.epic,
                            story_index: pos - 1,
                        })))
                    }
                }
            },
        }
    }
}

struct PromptPage {
    prompt: String,
    create_return_page: Box<dyn FnOnce(Option<String>) -> HandleInputResult>,
}

impl Page for PromptPage {
    fn draw(&self) -> Result<String, Box<dyn Error>> {
        Ok(self.prompt.clone())
    }

    fn handle_input(self: Box<Self>, input: &str) -> HandleInputResult {
        let input_maybe = match input.trim() {
            "" => None,
            input => Some(input.to_owned()),
        };

        (self.create_return_page)(input_maybe)
    }
}

struct StoryDetailsPage {
    repo: repo::EpicRepository,
    epic: models::Epic<models::WithId>,
    story_index: usize,
}

impl StoryDetailsPage {
    fn handle_update(
        mut self: Box<Self>,
        desc: Option<String>,
        assignee: Option<String>,
        status: Option<String>,
    ) -> HandleInputResult {
        let mut story = self
            .epic
            .iter_stories()
            .nth(self.story_index)
            .expect("Story being updated disappeared.")
            .clone();
        let old_desc;
        if let Some(desc) = desc {
            old_desc = story.description;
            story.description = desc;
        } else {
            old_desc = story.description.clone();
        }
        if let Some(status) = status {
            story.status = match status.as_str() {
                "O" => models::StoryStatus::Open,
                "I" => models::StoryStatus::InProgress,
                "R" => models::StoryStatus::Resolved,
                "C" => models::StoryStatus::Closed,
                _ => return Err((self, "Invalid status code.".to_owned())),
            };
        }
        story.assignee = assignee;
        self.epic
            .replace_story(move |story| old_desc == story.description, story)
            .expect("Failed to match story?!");

        let id = self
            .repo
            .update(self.epic)
            .expect("Error updating Epic in repo.");
        self.epic = match self.repo.lookup(&id) {
            Err(e) => {
                panic!("Error retrieving just stored Epic. Error: {:?}", e)
            }
            Ok(None) => panic!("Epic just stored was not found."),
            Ok(Some(epic)) => epic,
        };

        Ok(Some(self))
    }
}

impl Page for StoryDetailsPage {
    fn draw(&self) -> Result<String, Box<dyn Error>> {
        let story = self
            .epic
            .iter_stories()
            .nth(self.story_index)
            .ok_or("Story removed?!")?;

        Ok(format!(
            "Story in position {}:
            Description: {}
            Assignee: {}
            Status: {}

 [p] previous | [u] update story | [d] delete story\n\n",
            self.story_index + 1,
            story.description,
            match &story.assignee {
                None => "",
                Some(assignee) => assignee,
            },
            story.status,
        ))
    }

    fn handle_input(mut self: Box<Self>, input: &str) -> HandleInputResult {
        match input.trim() {
            "p" => Ok(Some(Box::new(EpicDetailsPage {
                repo: self.repo,
                epic: self.epic,
            }))),
            "u" => Ok(Some(Box::new(PromptPage {
                prompt: "New description (empty keeps previous): ".to_owned(),
                create_return_page: Box::new(move |desc_maybe| {
                    Ok(Some(Box::new(PromptPage {
                        prompt: "New assignee: ".to_owned(),
                        create_return_page: Box::new(|assignee_maybe| {
                            Ok(Some(Box::new(PromptPage {
                                prompt: "New status (O, I, R, C): ".to_owned(),
                                create_return_page: Box::new(|status_maybe| {
                                    self.handle_update(desc_maybe, assignee_maybe, status_maybe)
                                }),
                            })))
                        }),
                    })))
                }),
            }))),
            "d" => {
                let desc = self
                    .epic
                    .iter_stories()
                    .nth(self.story_index)
                    .expect("Story was removed?!")
                    .description
                    .clone();
                self.epic
                    .drop_stories(move |story| desc == story.description);

                Ok(Some(Box::new(EpicDetailsPage {
                    repo: self.repo,
                    epic: self.epic,
                })))
            }
            _ => Err((self, "Unknown option.".to_owned())),
        }
    }
}
