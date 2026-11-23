use std::fmt::{Debug, Display};

use serde::{Deserialize, Serialize};

pub type Id = u64;

#[derive(Debug, PartialEq, strum::EnumIter)]
pub enum EpicStatus {
    Open,
    InProgress,
    Done,
}

impl Display for EpicStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Open => "OPEN",
            Self::InProgress => "IN PROGRESS",
            Self::Done => "DONE",
        })
    }
}

#[derive(Debug, PartialEq, Clone)]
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
        self.id // TODO How to only make visible to repo?
    }

    pub fn with_id(mut self, id: Id) -> Result<Epic, EpicError> {
        if self.id.is_some() {
            return Err(EpicError::EpicAlreadyWithId(self, id));
        }

        self.id = Some(id);
        Ok(self)
    }

    pub fn status(&self) -> EpicStatus {
        let statuses = self.stories.iter().map(|story| story.status);
        statuses
            .fold(None, Self::fold_status)
            .unwrap_or(EpicStatus::Open)
    }

    fn fold_status(epic_status: Option<EpicStatus>, status: StoryStatus) -> Option<EpicStatus> {
        Some(match status {
            StoryStatus::Open => epic_status.unwrap_or(EpicStatus::Open),
            StoryStatus::InProgress => EpicStatus::InProgress,
            StoryStatus::Resolved | StoryStatus::Closed => match epic_status {
                None => EpicStatus::Done,
                Some(EpicStatus::Done) => EpicStatus::Done,
                Some(EpicStatus::InProgress) => EpicStatus::InProgress,
                Some(EpicStatus::Open) => EpicStatus::InProgress,
            },
        })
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

#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Serialize, strum::EnumIter)]
pub enum StoryStatus {
    Open,
    InProgress,
    Resolved,
    Closed,
}

impl Display for StoryStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Open => "OPEN",
            Self::InProgress => "IN PROGRESS",
            Self::Resolved => "RESOLVED",
            Self::Closed => "CLOSED",
        })
    }
}

#[derive(Debug, PartialEq, Clone)]
pub struct Story {
    pub description: String,
    pub status: StoryStatus,
    pub assignee: Option<String>,
}
