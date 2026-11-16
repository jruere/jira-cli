use strum::IntoEnumIterator;
use unicode_segmentation::UnicodeSegmentation;

use crate::models;
use crate::page_helpers::get_column_string;
use crate::repo;

const COLUMN_EPIC_ID: &str = "Id";
const COLUMN_EPIC_STORY_COUNT: &str = "Story #";
const COLUMN_EPIC_STATE: &str = "State";
const COLUMN_EPIC_DESC: &str = "Description";
const COLUMN_EPIC_DESC_MIN_WIDTH: usize = 10;

struct MainPageRow {
    epic_id: String,
    epic_desc: String,
    epic_story_count: String,
    epic_status: String,
}

impl From<&models::Epic> for MainPageRow {
    fn from(epic: &models::Epic) -> Self {
        MainPageRow {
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

pub trait Page {
    /***
     * Renders the page to a string. It will contain a list of actions users
     * can take (ex: navigate to epic detail page, create story, delete
     * epic, etc.)
     */
    fn draw(&self) -> Result<String, repo::EpicRepositoryError>;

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
    ) -> Result<Option<Box<dyn Page>>, (Box<dyn Page>, String)>;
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
    fn draw(&self) -> Result<String, repo::EpicRepositoryError> {
        // Compile time constant, but no idea how to calculate at compile time.
        let max_epic_state_width: usize = models::EpicStatus::iter()
            .map(|item| item.to_string().graphemes(true).count())
            .max()
            .unwrap(); // Enum cannot be empty.
        const VIEWPORT_WIDTH: usize = 70; // TODO Detect.
        let separator: &str = &("-".repeat(VIEWPORT_WIDTH) + "\n");

        let epics = self.repo.iter();
        let rows: Vec<MainPageRow> = epics.map(MainPageRow::from).collect();
        let max_epic_id_width = rows
            .iter()
            .map(|r| r.epic_id.len()) // Numeric, so can count bytes.
            .chain([COLUMN_EPIC_ID.len()]) // ASCII, so can count bytes.
            .max()
            .unwrap(); // Cannot be empty because of chained constant.
        let max_epic_story_count_width = rows
            .iter()
            .map(|r| r.epic_story_count.len()) // Numeric, so can count bytes.
            .chain([COLUMN_EPIC_STORY_COUNT.len()]) // ASCII, so can count bytes.
            .max()
            .unwrap(); // Cannot be empty because of chained constant.

        let title_sep = "_".repeat((VIEWPORT_WIDTH - " EPICS ".len()) / 2);
        let mut buff = format!(
            "{} EPICS {}\n| {} | {} | {} | {} |\n{}",
            title_sep,
            title_sep,
            get_column_string(max_epic_id_width, COLUMN_EPIC_ID),
            get_column_string(
                VIEWPORT_WIDTH
                    .checked_sub(
                        max_epic_id_width
                                + max_epic_story_count_width
                                + max_epic_state_width
                                + 3 * 3 // Inner separators.
                                + 2 * 2 // Margins.
                    )
                    .unwrap_or(COLUMN_EPIC_DESC_MIN_WIDTH),
                COLUMN_EPIC_DESC,
            ),
            get_column_string(max_epic_story_count_width, COLUMN_EPIC_STORY_COUNT),
            get_column_string(max_epic_state_width, COLUMN_EPIC_STATE),
            separator,
        );

        for row in &rows {
            buff.push_str(&format!(
                "| {} | {} | {} | {} |\n", // TODO Why can't extract into const?!
                get_column_string(max_epic_id_width, &row.epic_id),
                get_column_string(
                    VIEWPORT_WIDTH
                        - max_epic_id_width
                        - max_epic_story_count_width
                        - max_epic_state_width
                        - 3 * 3
                        - 2 * 2,
                    &row.epic_desc,
                ),
                get_column_string(max_epic_story_count_width, &row.epic_story_count),
                get_column_string(max_epic_state_width, &row.epic_status),
            ));
        }
        buff.push_str(separator);

        buff.push_str("\n\t[q] quit | [c] create epic | [:id:] navigate to epic\n");

        Ok(buff)
    }

    fn handle_input(
        self: Box<Self>,
        input: &str,
    ) -> Result<Option<Box<dyn Page>>, (Box<dyn Page>, String)> {
        match input {
            "c" => Ok(Some(Box::new(EpicCreationPage { repo: self.repo }))),
            "q" => Ok(None),
            epic_id_maybe => match epic_id_maybe.parse::<models::Id>() {
                Err(..) => Err((self, "Epic ID must be a number.".to_owned())),
                Ok(epic_id) => match self.repo.lookup(&epic_id) {
                    Err(e) => Err((self, format!("Unexpected error: {:?}", e))),
                    Ok(None) => Err((self, format!("Unknown Epic {}.", epic_id))),
                    // Only need a reference, but then the EpicRepository cannot be moved.
                    // The borrow checker is pretty blunt, failing for all branches.
                    Ok(Some(epic)) => Ok(Some(Box::new(EpicDetailsPage {
                        repo: self.repo,
                        epic: epic,
                    }))),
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
    fn draw(&self) -> Result<String, repo::EpicRepositoryError> {
        todo!()
    }

    fn handle_input(
        self: Box<Self>,
        input: &str,
    ) -> Result<Option<Box<dyn Page>>, (Box<dyn Page>, String)> {
        match input {
            "q" => Ok(None),
            _ => todo!(),
        }
    }
}

struct EpicCreationPage {
    repo: repo::EpicRepository,
}

impl Page for EpicCreationPage {
    fn draw(&self) -> Result<String, repo::EpicRepositoryError> {
        todo!()
    }

    fn handle_input(
        self: Box<Self>,
        input: &str,
    ) -> Result<Option<Box<dyn Page>>, (Box<dyn Page>, String)> {
        match input {
            "q" => Ok(None),
            _ => todo!(),
        }
    }
}
