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

type OptionalPage = Option<Pages>;
type PageError = (Pages, String);
type HandleInputResult = Result<OptionalPage, PageError>;

pub enum UiError {
    // The Box<Ui> trades access efficiency and ergonomics for memory efficiency.
    // A good tradeoff for seldomly used cases which would statically increase memory use.
    Recoverable(Box<Ui>, Box<dyn Error>),
    Fatal(Box<dyn Error>),
}

enum Pages {
    Main(MainPage),
    Prompt(PromptPage),
    EpicDetails(EpicDetailsPage),
    StoryDetails(StoryDetailsPage),
}

pub struct Ui {
    repo: repo::EpicRepository,
    current_page: Pages,
}

impl Ui {
    #[must_use]
    pub fn new(repo: repo::EpicRepository) -> Ui {
        Ui {
            repo,
            current_page: Pages::Main(MainPage {}),
        }
    }

    /**
     * Renders the page to a string. It will contain a list of actions users
     * can take (ex: navigate to epic detail page, create story, delete
     * epic, etc.)
     *
     * # Errors
     *
     * Returns Err for fatal errors, helping with debug and allowing cleanup.
     */
    pub fn draw(&mut self) -> Result<String, Box<dyn Error>> {
        match &self.current_page {
            Pages::Main(p) => p.draw(&self.repo),
            Pages::Prompt(p) => p.draw(&self.repo),
            Pages::EpicDetails(p) => p.draw(&self.repo),
            Pages::StoryDetails(p) => p.draw(&self.repo),
        }
    }

    /**
     * Handles user input.
     *
     * Returns Ok(None) when the application must quit.
     *
     * # Errors
     *
     * On error, the current page and an error message are returned. It's necessary to return
     * the current page, as it's moved.
     */
    pub fn handle_input(mut self, input: &str) -> Result<Option<Ui>, UiError> {
        let res = match self.current_page {
            Pages::Main(p) => p.handle_input(&mut self.repo, input),
            Pages::Prompt(p) => p.handle_input(&mut self.repo, input),
            Pages::EpicDetails(p) => p.handle_input(&mut self.repo, input),
            Pages::StoryDetails(p) => p.handle_input(&mut self.repo, input),
        };

        match res {
            Err((next_page, err_msg)) => Err(UiError::Recoverable(
                Box::new(Ui {
                    repo: self.repo,
                    current_page: next_page,
                }),
                err_msg.into(),
            )),
            Ok(next_page_maybe) => Ok(match next_page_maybe {
                None => None,
                Some(next_page) => Some(Ui {
                    repo: self.repo,
                    current_page: next_page,
                }),
            }),
        }
    }
}

#[must_use]
trait Page {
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
    fn draw(&self, repo: &repo::EpicRepository) -> Result<String, Box<dyn Error>>;

    /**
     * Handles user input, producing the next Page.
     *
     * # Errors
     *
     * On error, the current page and an error message are returned. It's necessary to return
     * the current page, as it's moved.
     */
    fn handle_input(self, repo: &mut repo::EpicRepository, input: &str) -> HandleInputResult;
}

struct MainPage {}

impl Page for MainPage {
    fn draw(&self, repo: &repo::EpicRepository) -> Result<String, Box<dyn Error>> {
        let epic_rows: Vec<Row<4>> = repo.iter().map(Row::from).collect();
        let mut buff = draw_table(
            "EPICS",
            &calculate_column_widths(VIEWPORT_WIDTH, &EPIC_HEADER, &epic_rows)?,
            &EPIC_HEADER.into(),
            &epic_rows,
        );
        buff.push_str("\n\t[q] quit | [c] create epic | [:id:] navigate to epic\n");

        Ok(buff)
    }

    fn handle_input(self, repo: &mut repo::EpicRepository, input: &str) -> HandleInputResult {
        match input.trim() {
            "c" => Ok(Some(Pages::Prompt(PromptPage {
                prompt: "\nEnter epic description: ".to_owned(),
                create_return_page: Box::new(|repo, epic_desc_maybe| match epic_desc_maybe {
                    None => Err((Pages::Main(MainPage {}), "User aborted.".to_owned())),
                    Some(epic_desc) => match repo.insert(models::Epic::new(epic_desc)) {
                        Err(e) => panic!("Failed to insert new epic ({:?}).", e),
                        Ok(..) => Ok(Some(Pages::Main(MainPage {}))),
                    },
                }),
            }))),
            "q" => match repo.save() {
                Err(e) => panic!("Failed to save changes! Error: {:?}", e), // TODO Return err, and don't quit.
                Ok(()) => Ok(None),
            },
            epic_id_maybe => match epic_id_maybe.parse::<models::Id>() {
                Err(..) => Err((
                    Pages::Main(MainPage {}),
                    "Epic ID must be a number.".to_owned(),
                )),
                Ok(epic_id) => match repo.lookup(&epic_id) {
                    Err(e) => panic!("Error loading epic which was just saved. Error: {:?}", e),
                    Ok(None) => panic!("Epic just saved was not found."),
                    // Only need a reference, but then the EpicRepository cannot be moved.
                    // The borrow checker is pretty blunt, failing for all branches.
                    Ok(Some(epic)) => Ok(Some(Pages::EpicDetails(EpicDetailsPage { epic }))),
                },
            },
        }
    }
}

struct EpicDetailsPage {
    epic: models::Epic<models::WithId>,
}

impl Page for EpicDetailsPage {
    fn draw(&self, _repo: &repo::EpicRepository) -> Result<String, Box<dyn Error>> {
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

    fn handle_input(mut self, repo: &mut repo::EpicRepository, input: &str) -> HandleInputResult {
        match input.trim() {
            "p" => Ok(Some(Pages::Main(MainPage {}))),
            "u" => Ok(Some(Pages::Prompt(PromptPage {
                prompt: "New epic description (empty keeps previous): ".to_owned(),
                create_return_page: Box::new(|repo, desc_maybe| {
                    if let Some(desc) = desc_maybe {
                        self.epic.description = desc;
                        let id = repo.update(self.epic).expect("Failed to insert new epic.");
                        self.epic = match repo.lookup(&id) {
                            Err(e) => panic!("Error looking up epic just added. Error: {:?}", e),
                            Ok(None) => panic!("Not found epic just added."),
                            Ok(Some(epic)) => epic,
                        };
                    }

                    Ok(Some(Pages::EpicDetails(EpicDetailsPage {
                        epic: self.epic,
                    })))
                }),
            }))),
            "d" => {
                repo.drop(self.epic);
                Ok(Some(Pages::Main(MainPage {})))
            }
            "c" => Ok(Some(Pages::Prompt(PromptPage {
                prompt: "Story description: ".to_owned(),
                create_return_page: Box::new(
                    move |_repo, story_desc_maybe| match story_desc_maybe {
                        None => Err((
                            Pages::EpicDetails(EpicDetailsPage { epic: self.epic }),
                            "User aborted.".to_owned(),
                        )),
                        Some(story_desc) => Ok(Some(Pages::Prompt(PromptPage {
                            prompt: "Enter assignee: ".to_owned(),
                            create_return_page: Box::new(|repo, assignee_maybe| {
                                let new_story = models::Story {
                                    description: story_desc,
                                    status: models::StoryStatus::Open,
                                    assignee: assignee_maybe,
                                };
                                self.epic
                                    .add_story(new_story)
                                    .expect("Failed to add Story to Epic.");
                                let id =
                                    repo.update(self.epic).expect("Failed to add updated Epic.");
                                self.epic = match repo.lookup(&id) {
                                    Err(e) => panic!("Failed to load saved Epic? Reason: {:?}", e),
                                    Ok(None) => panic!("Saved Epic not present?"),
                                    Ok(Some(epic)) => epic,
                                };

                                Ok(Some(Pages::EpicDetails(EpicDetailsPage {
                                    epic: self.epic,
                                })))
                            }),
                        }))),
                    },
                ),
            }))),
            pos_s => match pos_s.parse::<u8>() {
                Err(_) => Err((
                    Pages::EpicDetails(EpicDetailsPage { epic: self.epic }),
                    "Position must be numeric".to_owned(),
                )),
                Ok(pos) => {
                    let pos = pos as usize;
                    if pos > self.epic.iter_stories().count() || pos == 0 {
                        Err((
                            Pages::EpicDetails(EpicDetailsPage { epic: self.epic }),
                            "The position (base 1) is invalid.\n\n".to_owned(),
                        ))
                    } else {
                        Ok(Some(Pages::StoryDetails(StoryDetailsPage {
                            epic: self.epic,
                            story_index: pos - 1,
                        })))
                    }
                }
            },
        }
    }
}

type PromptFn = Box<dyn FnOnce(&mut repo::EpicRepository, Option<String>) -> HandleInputResult>;

struct PromptPage {
    prompt: String,
    create_return_page: PromptFn,
}

impl Page for PromptPage {
    fn draw(&self, _repo: &repo::EpicRepository) -> Result<String, Box<dyn Error>> {
        Ok(self.prompt.clone())
    }

    fn handle_input(self, repo: &mut repo::EpicRepository, input: &str) -> HandleInputResult {
        let input_maybe = match input.trim() {
            "" => None,
            input => Some(input.to_owned()),
        };

        (self.create_return_page)(repo, input_maybe)
    }
}

struct StoryDetailsPage {
    epic: models::Epic<models::WithId>,
    story_index: usize,
}

impl StoryDetailsPage {
    fn handle_update(
        mut self,
        repo: &mut repo::EpicRepository,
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
                _ => return Err((Pages::StoryDetails(self), "Invalid status code.".to_owned())),
            };
        }
        story.assignee = assignee;
        self.epic
            .replace_story(move |story| old_desc == story.description, story)
            .expect("Failed to match story?!");

        let id = repo
            .update(self.epic)
            .expect("Error updating Epic in repo.");
        self.epic = match repo.lookup(&id) {
            Err(e) => {
                panic!("Error retrieving just stored Epic. Error: {:?}", e)
            }
            Ok(None) => panic!("Epic just stored was not found."),
            Ok(Some(epic)) => epic,
        };

        Ok(Some(Pages::StoryDetails(self)))
    }
}

impl Page for StoryDetailsPage {
    fn draw(&self, _repo: &repo::EpicRepository) -> Result<String, Box<dyn Error>> {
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

    fn handle_input(mut self, _repo: &mut repo::EpicRepository, input: &str) -> HandleInputResult {
        match input.trim() {
            "p" => Ok(Some(Pages::EpicDetails(EpicDetailsPage {
                epic: self.epic,
            }))),
            "u" => Ok(Some(Pages::Prompt(PromptPage {
                prompt: "New description (empty keeps previous): ".to_owned(),
                create_return_page: Box::new(move |_repo, desc_maybe| {
                    Ok(Some(Pages::Prompt(PromptPage {
                        prompt: "New assignee: ".to_owned(),
                        create_return_page: Box::new(|_repo, assignee_maybe| {
                            Ok(Some(Pages::Prompt(PromptPage {
                                prompt: "New status (O, I, R, C): ".to_owned(),
                                create_return_page: Box::new(|repo, status_maybe| {
                                    self.handle_update(
                                        repo,
                                        desc_maybe,
                                        assignee_maybe,
                                        status_maybe,
                                    )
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

                Ok(Some(Pages::EpicDetails(EpicDetailsPage {
                    epic: self.epic,
                })))
            }
            _ => Err((Pages::StoryDetails(self), "Unknown option.".to_owned())),
        }
    }
}
