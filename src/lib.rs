pub mod models {
    use std::cell::RefCell;
    use std::fmt::Debug;
    use std::rc::{Rc, Weak};

    use super::repo;

    #[derive(Debug)]
    pub enum EpicStatus {
        Open,
        InProgress,
        Done,
    }

    #[derive(Debug)]
    pub struct Epic {
        id: Option<repo::Id>, // None when never persisted.
        self_: Weak<RefCell<Self>>,
        pub description: String,
        pub stories: Vec<Story>,
    }

    #[derive(Debug)]
    pub enum EpicError {
        DuplicateStory(Story),
    }

    impl Epic {
        pub fn new_rc(description: String) -> Rc<RefCell<Self>> {
            Rc::new_cyclic(|weak| {
                RefCell::new(Self {
                    id: None,
                    self_: weak.clone(),
                    description,
                    stories: Vec::new(),
                })
            })
        }

        pub fn get_id(&self) -> Option<repo::Id> {  // TODO How to only make visible to repo?
            self.id
        }

        pub fn with_id(mut self, id: repo::Id) -> Epic {
            self.id = Some(id);
            self
        }

        pub fn status(&self) -> EpicStatus {
            todo!()
        }

        /***
         * Assigns the Story to the Epic.
         *
         * If it was previously assigned to another Epic, it will now be assigned
         * to this one.
         *
         * The description is used as identity. TODO: This is dumb.
         */
        pub fn add_story(&mut self, mut new_story: Story) -> Result<(), EpicError> {
            let is_new = self
                .stories
                .iter()
                .filter(|epic_story| epic_story.description == new_story.description)
                .next()
                .is_none();
            if !is_new {
                return Err(EpicError::DuplicateStory(new_story));
            }

            new_story.epic = self.self_.clone();
            self.stories.push(new_story);

            Ok(())
        }
    }

    #[derive(Debug)]
    pub enum StoryStatus {
        Open,
        InProgress,
        Resolved,
        Closed,
    }

    pub struct Story {
        pub epic: Weak<RefCell<Epic>>, // Must be a weak ref to avoid a cycle.
        pub description: String,
        pub status: StoryStatus,
        pub assignee: String,
    }

    impl Debug for Story {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            let epic: Option<Rc<RefCell<Epic>>> = self.epic.upgrade();
            let epic_desc = epic.map(|epic| {
                let epic = epic.borrow();
                epic.description.clone() // TODO How to avoid cloning.
            });
            let epic_dbg = format!("Epic({:?})", epic_desc);
            f.debug_struct("Story")
                .field("epic", &epic_dbg)
                .field("description", &self.description)
                .field("status", &self.status)
                .field("assignee", &self.assignee)
                .finish()
        }
    }
}

pub mod repo {
    use std::collections::HashMap;
    use std::error::Error;
    use std::fmt::Display;

    use super::models;

    pub type Id = u64;

    pub struct EpicRepository {
        id_to_epic: HashMap<Id, models::Epic>,
        last_id: Id,
    }

    pub enum EpicRepositoryError {
        ParseError(Box<dyn Error>),
        UnexpectedError(Box<dyn Display>),
    }

    impl EpicRepository {
        pub fn new() -> Self {
            Self {
                id_to_epic: HashMap::new(),
                last_id: 0,
            }
        }

        pub fn from_json(data: &str) -> Result<Self, EpicRepositoryError> {
            if data.is_empty() {
                return Ok(EpicRepository::new());
            }

            todo!()
        }

        pub fn to_json(&self) -> Result<String, EpicRepositoryError> {
            if self.id_to_epic.is_empty() && self.last_id == 0 {
                return Ok("".to_owned());
            }

            todo!()
        }

        pub fn lookup(&self, epic_id: &Id) -> Result<Option<&models::Epic>, EpicRepositoryError> {
            Ok(self.id_to_epic.get(epic_id))
        }

        pub fn insert_or_replace(
            &mut self,
            mut epic: models::Epic,
        ) -> Result<(), EpicRepositoryError> {
            let id;
            (id, epic) = self.get_or_set_id(epic);

            self.id_to_epic.insert(id, epic);

            Ok(())
        }

        fn inc_and_return_id(&mut self) -> Id {
            let id = self.last_id;

            self.last_id += 1;

            id
        }

        fn get_or_set_id(&mut self, epic: models::Epic) -> (Id, models::Epic) {
            if epic.get_id().is_none() {
                let id = self.inc_and_return_id();
                (id, epic.with_id(id))
            } else {
                (epic.get_id().unwrap(), epic)
            }
        }

        /**
         * Removes an Epic for the repository.
         *
         * :returns: whether the Id was in the repository.
         */
        pub fn drop(&mut self, epic: &models::Epic) {
            if let Some(id) = epic.get_id() {
                self.id_to_epic.remove(&id);
            }
        }
    }
}
