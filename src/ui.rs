use std::fmt::Debug;

use crate::models;
use crate::page_helpers::{calculate_column_widths, draw_table};
use crate::repo;

const VIEWPORT_WIDTH: usize = 70; // TODO Detect.

const COLUMN_EPIC_ID: &str = "Id";
const COLUMN_EPIC_STORY_COUNT: &str = "Story #";
const COLUMN_EPIC_STATE: &str = "State";
const COLUMN_EPIC_DESC: &str = "Description";
const EPIC_COLUMN_NAMES: [&str; 4] = [
    COLUMN_EPIC_ID,
    COLUMN_EPIC_DESC,
    COLUMN_EPIC_STORY_COUNT,
    COLUMN_EPIC_STATE,
];

const STORY_COLUMN_DESC: &str = "Description";
const STORY_COLUMN_STATUS: &str = "Status";
const STORY_COLUMN_ASSIGNEE: &str = "Assignee";
const STORY_COLUMN_NAMES: [&str; 3] = [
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

struct EpicRow {
    pub epic_id: String,
    pub epic_desc: String,
    pub epic_story_count: String,
    pub epic_status: String,
}

impl EpicRow {
    pub fn as_array(&self) -> [&str; 4] {
        [
            self.epic_id.as_str(),
            self.epic_desc.as_str(),
            self.epic_story_count.as_str(),
            self.epic_status.as_str(),
        ]
    }
}

impl From<&crate::models::Epic> for EpicRow {
    fn from(epic: &crate::models::Epic) -> Self {
        EpicRow {
            epic_id: epic
                .get_id()
                .map(|id| id.to_string())
                .unwrap_or("?".to_owned()), // TODO Could there be new Epics in the main page?
            epic_desc: epic.description.clone(),
            epic_story_count: epic.stories.len().to_string(),
            epic_status: epic.status().to_string(),
        }
    }
}

struct StoryRow {
    desc: String,
    status: String,
    assignee: String,
}

impl StoryRow {
    pub fn as_array(&self) -> [&str; 3] {
        [
            self.desc.as_str(),
            self.status.as_str(),
            self.assignee.as_str(),
        ]
    }
}

impl From<&models::Story> for StoryRow {
    fn from(story: &models::Story) -> Self {
        StoryRow {
            desc: story.description.clone(),
            status: story.status.to_string(),
            assignee: story.assignee.clone(),
        }
    }
}

struct MainPage {
    repo: repo::EpicRepository,
}

impl Page for MainPage {
    fn draw(&self) -> Result<String, Box<dyn Debug>> {
        let epics = self.repo.iter();
        let main_page_rows: Vec<EpicRow> = epics.map(EpicRow::from).collect();
        let rows: Vec<[&str; 4]> = main_page_rows.iter().map(|er| er.as_array()).collect();
        let mut buff = match draw_table(
            "EPICS",
            calculate_column_widths(VIEWPORT_WIDTH, &EPIC_COLUMN_NAMES, &rows),
            EPIC_COLUMN_NAMES,
            rows,
        ) {
            Err(e) => return Err(Box::new(e)),
            Ok(t) => t,
        };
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
                            epic: epic,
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
        let epic_row = EpicRow::from(&self.epic);
        let epic_rows = [epic_row.as_array()];
        let mut buff = match draw_table(
            "EPIC",
            calculate_column_widths(VIEWPORT_WIDTH, &EPIC_COLUMN_NAMES, &epic_rows),
            EPIC_COLUMN_NAMES,
            epic_rows,
        ) {
            Ok(t) => t,
            Err(e) => return Err(Box::new(e)),
        };
        drop(epic_row);

        buff += "\n\n";

        let story_rows: Vec<StoryRow> = self.epic.stories.iter().map(StoryRow::from).collect();
        let story_row_arrs: Vec<[&str; 3]> = story_rows.iter().map(|sr| sr.as_array()).collect();
        let stories_table = match draw_table(
            "Stories",
            calculate_column_widths(VIEWPORT_WIDTH, &STORY_COLUMN_NAMES, &story_row_arrs),
            STORY_COLUMN_NAMES,
            story_row_arrs,
        ) {
            Ok(t) => t,
            Err(e) => return Err(Box::new(e)),
        };
        buff += &stories_table;

        buff += "\n\n\t[p] previous | [u] update epic | [d] delete epic | [c] create story | [:id:] navigate to story\n\n";

        Ok(buff)
    }

    fn handle_input(self: Box<Self>, input: &str) -> (Option<Box<dyn Page>>, Result<(), String>) {
        match input.trim() {
            "p" => (Some(Box::new(MainPage { repo: self.repo })), Ok(())),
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
