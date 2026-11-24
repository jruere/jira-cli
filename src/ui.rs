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

    fn handle_input(
        self: Box<Self>,
        input: &str,
    ) -> Result<Option<Box<dyn Page>>, (Box<dyn Page>, String)> {
        match input.trim() {
            "c" => Ok(Some(Box::new(EpicCreationPage { repo: self.repo }))),
            "q" => match self.repo.save() {
                Err(e) => Err((self, format!("Failed to save changes! Error: {:?}", e))),
                Ok(()) => Ok(None),
            },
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
    ) -> Result<Option<Box<dyn Page>>, (Box<dyn Page>, String)> {
        match input.trim() {
            "p" => Ok(Some(Box::new(MainPage { repo: self.repo }))),
            "u" => {
                todo!();
            }
            "d" => {
                self.repo.drop(self.epic);
                Ok(Some(Box::new(MainPage { repo: self.repo })))
            }
            "c" => Ok(Some(Box::new(StoryCreationPage {
                repo: self.repo,
                epic: self.epic,
                create_return_page: Box::new(move |mut repo, mut epic, story_maybe| {
                    if let Some(story) = story_maybe {
                        epic.add_story(story).expect("Failed to add Story to Epic.");
                        let id = repo
                            .insert_or_replace(epic)
                            .expect("Failed to add updated Epic.");
                        epic = match repo.lookup(&id) {
                            Err(e) => panic!("Failed to load saved Epic? Reason: {:?}", e),
                            Ok(None) => panic!("Saved Epic not present?"),
                            Ok(Some(epic)) => epic,
                        };
                    }
                    Box::new(EpicDetailsPage { repo, epic })
                }),
            }))),
            pos_s => match pos_s.parse::<u8>() {
                Err(_) => Err((self, "Position must be numeric".to_owned())),
                Ok(pos) => {
                    let pos = pos as usize;
                    if pos > self.epic.stories.len() || pos == 0 {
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
    ) -> Result<Option<Box<dyn Page>>, (Box<dyn Page>, String)> {
        match input.trim() {
            "" => println!("User aborted."),
            desc => {
                let res = self
                    .repo
                    .insert_or_replace(models::Epic::new(desc.to_owned()));
                if let Err(e) = res {
                    return Err((self, format!("Failed to insert new epic ({:?}).", e)));
                }
            }
        }

        Ok(Some(Box::new(MainPage { repo: self.repo })))
    }
}

struct StoryCreationPage {
    repo: repo::EpicRepository,
    epic: models::Epic,
    /**
     * Page where to send the new Story, or None if creation was aborted.
     */
    create_return_page:
        Box<dyn FnOnce(repo::EpicRepository, models::Epic, Option<models::Story>) -> Box<dyn Page>>,
}

impl Page for StoryCreationPage {
    fn draw(&self) -> Result<String, Box<dyn Debug>> {
        Ok("Story description: ".to_owned())
    }

    fn handle_input(
        self: Box<Self>,
        input: &str,
    ) -> Result<Option<Box<dyn Page>>, (Box<dyn Page>, String)> {
        match input.trim() {
            "" => {
                println!("User aborted.");
                Ok(Some(Box::new(EpicDetailsPage {
                    repo: self.repo,
                    epic: self.epic,
                })))
            }
            desc => Ok(Some(Box::new(StoryCreationPage2 {
                repo: self.repo,
                epic: self.epic,
                create_return_page: self.create_return_page,
                desc: desc.to_owned(),
            }))),
        }
    }
}

struct StoryCreationPage2 {
    repo: repo::EpicRepository,
    epic: models::Epic,
    /**
     * Page where to send the new Story, or None if creation was aborted.
     */
    create_return_page:
        Box<dyn FnOnce(repo::EpicRepository, models::Epic, Option<models::Story>) -> Box<dyn Page>>,
    desc: String,
}

impl Page for StoryCreationPage2 {
    fn draw(&self) -> Result<String, Box<dyn Debug>> {
        Ok("Enter assignee: ".to_owned())
    }

    fn handle_input(
        self: Box<Self>,
        input: &str,
    ) -> Result<Option<Box<dyn Page>>, (Box<dyn Page>, String)> {
        let assignee = match input.trim() {
            "" => None,
            assignee => Some(assignee.to_owned()),
        };
        let new_story = models::Story {
            description: self.desc,
            status: models::StoryStatus::Open,
            assignee,
        };

        Ok(Some((self.create_return_page)(
            self.repo,
            self.epic,
            Some(new_story),
        )))
    }
}

struct StoryDetailsPage {
    repo: repo::EpicRepository,
    epic: models::Epic,
    story_index: usize,
}

impl Page for StoryDetailsPage {
    fn draw(&self) -> Result<String, Box<dyn Debug>> {
        let story = &self.epic.stories[self.story_index];
        Ok(format!(
            "Story in position {}:
            Description: {}
            Assignee: {}

            [p] previous | [u] update story | [d] delete story

            ",
            self.story_index + 1,
            story.description,
            match &story.assignee {
                None => "",
                Some(assignee) => assignee,
            },
        ))
    }

    fn handle_input(
        mut self: Box<Self>,
        input: &str,
    ) -> Result<Option<Box<dyn Page>>, (Box<dyn Page>, String)> {
        match input.trim() {
            "p" => Ok(Some(Box::new(EpicDetailsPage {
                repo: self.repo,
                epic: self.epic,
            }))),
            "u" => {
                let story_index = self.story_index;
                Ok(Some(Box::new(StoryCreationPage {
                    repo: self.repo,
                    epic: self.epic,
                    create_return_page: Box::new(move |mut repo, mut epic, story_maybe| {
                        if let Some(story) = story_maybe {
                            epic.stories[story_index] = story;
                            let id = repo.insert_or_replace(epic).expect("Failed to update epic in repo.");
                            epic = match repo.lookup(&id) {
                                Err(e) => panic!("Failed to retrieve saved epic. Error: {:?}", e),
                                Ok(None) => panic!("Failed to find just saved epic."),
                                Ok(Some(epic)) => epic,
                            };
                        }

                        Box::new(EpicDetailsPage {
                            repo,
                            epic,
                        })
                    }),
                })))
            }
            "d" => {
                self.epic.stories.remove(self.story_index);

                Ok(Some(Box::new(EpicDetailsPage {
                    repo: self.repo,
                    epic: self.epic,
                })))
            }
            _ => Err((self, "Unknown option.".to_owned())),
        }
    }
}
