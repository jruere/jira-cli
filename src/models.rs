use std::fmt::Debug;

use serde::{Deserialize, Serialize};

pub type Id = u64;

#[derive(Debug)]
pub enum EpicStatus {
    Open,
    InProgress,
    Done,
}

#[derive(Debug, PartialEq)]
pub struct Epic {
    id: Option<Id>, // None when never persisted.
    pub description: String,
    pub stories: Vec<Story>,
}

#[derive(Debug)]
pub enum EpicError {
    DuplicateStory(Story),
    EpicAlreadyWithId(Epic, Id),
}

impl Epic {
    pub fn new(description: String) -> Self {
        Self {
            id: None,
            description,
            stories: Vec::new(),
        }
    }

    pub fn get_id(&self) -> Option<Id> {
        // TODO How to only make visible to repo?
        self.id
    }

    pub fn with_id(mut self, id: Id) -> Result<Epic, EpicError> {
        if self.id.is_some() {
            return Err(EpicError::EpicAlreadyWithId(self, id));
        }

        self.id = Some(id);
        Ok(self)
    }

    pub fn status(&self) -> EpicStatus {
        todo!()
    }

    /***
     * Assigns the Story to the Epic.
     *
     * The description is used as identity. TODO: This is dumb.
     */
    pub fn add_story(&mut self, new_story: Story) -> Result<(), EpicError> {
        let is_new = self
            .stories
            .iter()
            .filter(|epic_story| epic_story.description == new_story.description)
            .next()
            .is_none();
        if !is_new {
            return Err(EpicError::DuplicateStory(new_story));
        }

        self.stories.push(new_story);

        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Serialize)]
pub enum StoryStatus {
    Open,
    InProgress,
    Resolved,
    Closed,
}

#[derive(Debug, PartialEq)]
pub struct Story {
    pub description: String,
    pub status: StoryStatus,
    pub assignee: String,
}
