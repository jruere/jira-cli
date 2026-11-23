use std::fmt::Debug;

use crate::models;
use crate::page_helpers::{Row, calculate_column_widths, draw_table};
use crate::repo;

const VIEWPORT_WIDTH: usize = 70; // TODO Detect.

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

pub trait Page {
    /***
     * Renders the page to a string. It will contain a list of actions users
     * can take (ex: navigate to epic detail page, create story, delete
     * epic, etc.)
     */
    fn draw(&self) -> Result<String, Box<dyn Debug>>;

    /***
     * Handles user input, producing the next Page.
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
    ) -> (Option<Box<dyn Page>>, Result<(), String>);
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
    fn draw(&self) -> Result<String, Box<dyn Debug>> {
        let epics = self.repo.iter();
        let epic_rows: Vec<Box<dyn Row<4>>> = epics.map(<Box<dyn Row<4>>>::from).collect();
        let mut buff = draw_table(
            "EPICS",
            calculate_column_widths(VIEWPORT_WIDTH, &EPIC_HEADER, &epic_rows),
            &EPIC_HEADER,
            epic_rows.iter(),
        )
        .map_err(|e| Box::new(e) as Box<dyn Debug>)?;
        buff.push_str("\n\t[q] quit | [c] create epic | [:id:] navigate to epic\n");

        Ok(buff)
    }

    fn handle_input(self: Box<Self>, input: &str) -> (Option<Box<dyn Page>>, Result<(), String>) {
        match input.trim() {
            "c" => (Some(Box::new(EpicCreationPage { repo: self.repo })), Ok(())),
            "q" => match self.repo.save() {
                Err(e) => (
                    Some(self),
                    Err(format!("Failed to save changes! Error: {:?}", e)),
                ),
                Ok(()) => (None, Ok(())),
            },
            epic_id_maybe => match epic_id_maybe.parse::<models::Id>() {
                Err(..) => (Some(self), Err("Epic ID must be a number.".to_owned())),
                Ok(epic_id) => match self.repo.lookup(&epic_id) {
                    Err(e) => (Some(self), Err(format!("Unexpected error: {:?}", e))),
                    Ok(None) => (Some(self), Err(format!("Unknown Epic {}.", epic_id))),
                    // Only need a reference, but then the EpicRepository cannot be moved.
                    // The borrow checker is pretty blunt, failing for all branches.
                    Ok(Some(epic)) => (
                        Some(Box::new(EpicDetailsPage {
                            repo: self.repo,
                            epic,
                        })),
                        Ok(()),
                    ),
                },
            },
        }
    }
}

struct EpicDetailsPage {
    repo: repo::EpicRepository,
    epic: models::Epic,
}

impl Page for EpicDetailsPage {
    fn draw(&self) -> Result<String, Box<dyn Debug>> {
        let epic_rows = [<Box<dyn Row<4>>>::from(&self.epic)];
        let mut buff = draw_table(
            "EPIC",
            calculate_column_widths(VIEWPORT_WIDTH, &EPIC_HEADER, &epic_rows),
            &EPIC_HEADER,
            epic_rows.iter(),
        )
        .map_err(|e| Box::new(e) as Box<dyn Debug>)?;

        buff += "\n\n";

        let story_rows: Vec<Box<dyn Row<3>>> = self
            .epic
            .stories
            .iter()
            .map(<Box<dyn Row<3>>>::from)
            .collect();
        let stories_table = draw_table(
            "Stories",
            calculate_column_widths(VIEWPORT_WIDTH, &STORY_HEADER, &story_rows),
            &STORY_HEADER,
            story_rows.iter(),
        )
        .map_err(|e| Box::new(e) as Box<dyn Debug>)?;
        buff += &stories_table;

        buff += "\n\n\t[p] previous | [u] update epic | [d] delete epic | [c] create story | [:pos:] navigate to story\n\n";

        Ok(buff)
    }

    fn handle_input(
        mut self: Box<Self>,
        input: &str,
    ) -> (Option<Box<dyn Page>>, Result<(), String>) {
        match input.trim() {
            "p" => (Some(Box::new(MainPage { repo: self.repo })), Ok(())),
            "u" => {
                todo!();
                // (Some(), Ok(()))
            }
            "d" => {
                self.repo.drop(self.epic);
                (Some(Box::new(MainPage { repo: self.repo })), Ok(()))
            }
            "c" => (
                Some(Box::new(StoryCreationPage {
                    repo: self.repo,
                    epic: self.epic,
                })),
                Ok(()),
            ),
            pos_s => match pos_s.parse::<u8>() {
                Ok(pos) => todo!(),
                Err(_) => (Some(self), Err("Position must be numeric".to_owned())),
            },
            _ => todo!(),
        }
    }
}

struct EpicCreationPage {
    repo: repo::EpicRepository,
}

impl Page for EpicCreationPage {
    fn draw(&self) -> Result<String, Box<dyn Debug>> {
        Ok("\nEnter epic description: ".to_owned())
    }

    fn handle_input(
        mut self: Box<Self>,
        input: &str,
    ) -> (Option<Box<dyn Page>>, Result<(), String>) {
        match input.trim() {
            "" => println!("User aborted."),
            desc => {
                let res = self
                    .repo
                    .insert_or_replace(models::Epic::new(desc.to_owned()));
                if let Err(e) = res {
                    return (
                        Some(self),
                        Err(format!("Failed to insert new epic ({:?}).", e)),
                    );
                }
            }
        }

        (Some(Box::new(MainPage { repo: self.repo })), Ok(()))
    }
}

struct StoryCreationPage {
    repo: repo::EpicRepository,
    epic: models::Epic,
}

impl Page for StoryCreationPage {
    fn draw(&self) -> Result<String, Box<dyn Debug>> {
        Ok("Story description: ".to_owned())
    }

    fn handle_input(self: Box<Self>, input: &str) -> (Option<Box<dyn Page>>, Result<(), String>) {
        match input.trim() {
            "" => {
                println!("User aborted.");
                (
                    Some(Box::new(EpicDetailsPage {
                        repo: self.repo,
                        epic: self.epic,
                    })),
                    Ok(()),
                )
            }
            desc => (
                Some(Box::new(StoryCreationPage2 {
                    repo: self.repo,
                    epic: self.epic,
                    desc: desc.to_owned(),
                })),
                Ok(()),
            ),
        }
    }
}

struct StoryCreationPage2 {
    repo: repo::EpicRepository,
    epic: models::Epic,
    desc: String,
}

impl Page for StoryCreationPage2 {
    fn draw(&self) -> Result<String, Box<dyn Debug>> {
        Ok("Enter assignee: ".to_owned())
    }

    fn handle_input(
        mut self: Box<Self>,
        input: &str,
    ) -> (Option<Box<dyn Page>>, Result<(), String>) {
        let assignee = match input.trim() {
            "" => None,
            assignee => Some(assignee.to_owned()),
        };

        let res = match self.epic.add_story(models::Story {
            description: self.desc,
            status: models::StoryStatus::Open,
            assignee,
        }) {
            Err(e) => Err(format!("Failed to add Story to Epic. Reason: {:?}", e)),
            Ok(()) => match self.repo.insert_or_replace(self.epic) {
                Err(e) => panic!("Failed to add save updated Epic. Reason: {:?}", e),
                Ok(id) => match self.repo.lookup(&id) {
                    Err(e) => panic!("Failed to load saved Epic? Reason: {:?}", e),
                    Ok(None) => panic!("Saved Epic not present?"),
                    Ok(Some(epic)) => {
                        self.epic = epic;

                        Ok(())
                    }
                },
            },
        };

        (
            Some(Box::new(EpicDetailsPage {
                repo: self.repo,
                epic: self.epic,
            })),
            res,
        )
    }
}
