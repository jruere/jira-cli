use std::fmt::{Debug, Display};
use std::marker::PhantomData;
use std::num::NonZero;

use serde::{Deserialize, Serialize};

pub type Id = NonZero<u64>;

#[derive(Debug, PartialEq)]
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
pub struct WithoutId {}

#[derive(Debug, PartialEq, Clone)]
pub struct WithId {}

#[derive(Debug, PartialEq, Clone)]
pub struct Epic<State> {
    // TODO Implement typed state for draft vs saved.
    id: Option<Id>, // None when never persisted.
    pub description: String,
    stories: Vec<Story>,
    _state: PhantomData<State>,
}

#[derive(Debug, thiserror::Error)]
pub enum EpicError {
    #[error("a Story with the same description is already in this Epic: {:?}", .0.description)]
    DuplicateStory(Story),
    #[error("predicate did not match any Story")]
    StoryNotFound,
}

impl<State> Epic<State> {
    #[must_use]
    pub fn status(&self) -> EpicStatus {
        let statuses = self.stories.iter().map(|story| story.status);
        statuses
            .fold(None, |acc, status| Some(Self::fold_status(acc, status)))
            .unwrap_or(EpicStatus::Open)
    }

    #[must_use]
    fn fold_status(epic_status: Option<EpicStatus>, status: StoryStatus) -> EpicStatus {
        match (epic_status, status) {
            (None | Some(EpicStatus::Open), StoryStatus::Open) => EpicStatus::Open,
            (_, StoryStatus::InProgress | StoryStatus::Open)
            | (
                Some(EpicStatus::Open | EpicStatus::InProgress),
                StoryStatus::Resolved | StoryStatus::Closed,
            ) => EpicStatus::InProgress,
            (_, StoryStatus::Resolved | StoryStatus::Closed) => EpicStatus::Done,
        }
    }

    /**
     * Assigns the Story to the Epic.
     *
     * The description is used as identity. TODO: This is dumb.
     *
     * # Errors
     *
     * Duplicate Story descriptions are not allowed.
     */
    pub fn add_story(&mut self, new_story: Story) -> Result<(), EpicError> {
        let is_new = self
            .stories
            .iter()
            .find(|epic_story| epic_story.description == new_story.description)
            .is_none();
        if !is_new {
            return Err(EpicError::DuplicateStory(new_story));
        }

        self.stories.push(new_story);

        Ok(())
    }

    /**
     * Replaces the first story matched by the predicate.
     *
     * The new Story will have the position of the replaced one.
     *
     * # Errors
     *
     * - `StoryNotFound` when the predicate fails to match a Story.
     */
    pub fn replace_story(
        &mut self,
        predicate: impl Fn(&Story) -> bool,
        new: Story,
    ) -> Result<(), EpicError> {
        let (idx, _) = self
            .stories
            .iter()
            .enumerate()
            .find(|(_, s)| predicate(s))
            .ok_or(EpicError::StoryNotFound)?;

        // TODO Checked new is not a duplicate of another.

        self.stories[idx] = new;

        Ok(())
    }

    /**
     * Drops all Stories matched by the predicate.
     */
    pub fn drop_stories(&mut self, predicate: impl Fn(&Story) -> bool) {
        let indices_to_remove = self
            .stories
            .iter()
            .enumerate()
            .rev()
            .filter(|(_, story)| predicate(story))
            .map(|(i, _)| i)
            .collect::<Vec<_>>();
        for i in indices_to_remove {
            self.stories.remove(i);
        }
    }

    pub fn iter_stories(&self) -> impl Iterator<Item = &Story> {
        self.stories.iter()
    }
}

impl Epic<WithId> {
    /**
     * Gets the Id.
     *
     * # Panics
     *
     * It doesn't, as this type always has an Id.
     */
    #[must_use]
    pub fn id(&self) -> Id {
        self.id.expect("Id was None") // TODO How to only make visible to repo?
    }
}

impl Epic<WithoutId> {
    #[must_use]
    pub fn new(description: impl Into<String>) -> Self {
        Self {
            id: None,
            description: description.into(),
            stories: Vec::new(),
            _state: PhantomData,
        }
    }

    /**
     * Returns the Epic with the given Id.
     *
     * Meant to be used by `crate::repo::EpicRepository` only.
     *
     * # Panics
     *
     * It doesn't, as this type never has an Id.
     */
    #[must_use]
    pub(in crate) fn with_id(self, id: Id) -> Epic<WithId> {
        assert!(self.id.is_none());

        Epic {
            id: Some(id),
            description: self.description,
            stories: self.stories,
            _state: PhantomData,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Serialize)]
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

#[cfg(test)]
mod test {
    use super::*;

    mod epic {
        use super::*;

        use proptest::prelude::*;

        #[test]
        fn when_there_are_no_stories_then_it_has_status_open() {
            let subject = Epic::new("an epic");

            let actual = subject.status();

            assert_eq!(EpicStatus::Open, actual);
        }

        fn any_story_status_strategy() -> impl Strategy<Value = StoryStatus> {
            prop_oneof![
                Just(StoryStatus::Open),
                Just(StoryStatus::InProgress),
                Just(StoryStatus::Resolved),
                Just(StoryStatus::Closed),
            ]
        }

        proptest! {
            #[test]
            fn when_stories_are_open_then_it_has_status_open(story_count in 1..3) {
                let mut subject = Epic::new("an epic");
                for i in 0..story_count {
                    subject.add_story(Story { description: i.to_string(), status: StoryStatus::Open, assignee: None })?;
                }

                let actual = subject.status();

                assert_eq!(EpicStatus::Open, actual);
            }

            #[test]
            fn when_one_story_is_open_or_inprogress_then_it_cannot_be_done(
                pre in prop::collection::vec(any_story_status_strategy(), 0..3),
                not_done in prop_oneof![
                    Just(StoryStatus::Open),
                    Just(StoryStatus::InProgress),
                ],
                post in prop::collection::vec(any_story_status_strategy(), 0..3),
            ) {
                let mut subject = Epic::new("an epic");
                let statuses = pre.into_iter().chain(std::iter::once(not_done)).chain(post);
                for (i, status) in statuses.enumerate() {
                    subject.add_story(Story { description: i.to_string(), status, assignee: None })?;
                }

                let actual = subject.status();

                prop_assert_ne!(EpicStatus::Done, actual);
            }

            #[test]
            fn when_one_story_is_inprogress_then_it_is_inprogress(
                pre in prop::collection::vec(any_story_status_strategy(), 0..3),
                post in prop::collection::vec(any_story_status_strategy(), 0..3),
            ) {
                let mut subject = Epic::new("an epic");
                let statuses = pre.into_iter().chain(std::iter::once(StoryStatus::InProgress)).chain(post);
                for (i, status) in statuses.enumerate() {
                    subject.add_story(Story { description: i.to_string(), status, assignee: None })?;
                }

                let actual = subject.status();

                prop_assert_eq!(EpicStatus::InProgress, actual);
            }

            #[test]
            fn when_all_stories_are_done_then_it_is_done(
                statuses in prop::collection::vec(prop_oneof![Just(StoryStatus::Resolved), Just(StoryStatus::Closed)], 1..3),
            ) {
                let mut subject = Epic::new("an epic");
                for (i, status) in statuses.into_iter().enumerate() {
                    subject.add_story(Story { description: i.to_string(), status, assignee: None })?;
                }

                let actual = subject.status();

                prop_assert_eq!(EpicStatus::Done, actual);
            }
        }
    }
}
