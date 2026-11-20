use std::collections::{HashMap, hash_map};
use std::error::Error;
use std::fmt::Debug;
use std::{fs, io};

use serde::{Deserialize, Serialize};

use super::models;

#[derive(Debug, Deserialize, Serialize)]
struct EpicEntry {
    id: models::Id,
    description: String,
    stories: Vec<StoryEntry>,
}

impl TryFrom<&models::Epic> for EpicEntry {
    type Error = EpicRepositoryError;

    fn try_from(epic: &models::Epic) -> Result<Self, Self::Error> {
        Ok(Self {
            id: epic
                .get_id()
                .ok_or(EpicRepositoryError::SerializationError(format!(
                    "Missing ID: {:?}",
                    epic
                )))?,
            description: epic.description.clone(),
            stories: epic.stories.iter().map(StoryEntry::from).collect(),
        })
    }
}

#[derive(Debug, Deserialize, Serialize)]
struct StoryEntry {
    description: String,
    status: models::StoryStatus,
    assignee: String,
}

impl From<&models::Story> for StoryEntry {
    fn from(story: &models::Story) -> Self {
        Self {
            description: story.description.clone(),
            status: story.status,
            assignee: story.assignee.clone(),
        }
    }
}

impl Into<models::Story> for StoryEntry {
    fn into(self) -> models::Story {
        models::Story {
            description: self.description,
            status: self.status,
            assignee: self.assignee,
        }
    }
}

#[derive(Debug)]
pub struct EpicRepository {
    backing_filename: String,
    id_to_epic: HashMap<models::Id, models::Epic>,
    last_id: models::Id,
}

#[derive(Debug)]
pub enum EpicRepositoryError {
    DataError(models::EpicError),
    IoError(io::Error),
    ParseError(Box<dyn Error>),
    SerializationError(String),
    UnexpectedError(Box<dyn Debug>),
}

impl From<models::EpicError> for EpicRepositoryError {
    fn from(err: models::EpicError) -> Self {
        EpicRepositoryError::DataError(err)
    }
}

impl From<io::Error> for EpicRepositoryError {
    fn from(err: io::Error) -> Self {
        EpicRepositoryError::IoError(err)
    }
}

impl EpicRepository {
    pub fn new(backing_filename: String) -> Result<Self, EpicRepositoryError> {
        // Check file is usable as backing file.
        fs::File::options()
            .create(true)
            .read(true)
            .write(true)
            .open(&backing_filename)?;

        let (last_id, id_to_epic) = match fs::read_to_string(&backing_filename) {
            Ok(data) => Self::from_json(&data)?,
            Err(e) => {
                // TODO Match on ErrorKind.
                if e.kind() != io::ErrorKind::NotFound {
                    return Err(EpicRepositoryError::from(e));
                }

                (0, HashMap::new())
            }
        };

        Ok(Self {
            backing_filename,
            id_to_epic,
            last_id,
        })
    }

    fn from_json(
        data: &str,
    ) -> Result<(models::Id, HashMap<models::Id, models::Epic>), EpicRepositoryError> {
        let data = data.trim();
        let mut last_id = 0;
        let mut id_to_epic = HashMap::new();

        let epic_entries: Vec<EpicEntry> = if data.is_empty() {
            vec![]
        } else {
            serde_json::from_str(data).map_err(|e| EpicRepositoryError::ParseError(Box::new(e)))?
        };
        for entry in epic_entries {
            if entry.id > last_id {
                last_id = entry.id;
            }

            let mut epic = models::Epic::new(entry.description).with_id(entry.id)?;
            for story_entry in entry.stories {
                epic.add_story(Into::into(story_entry))?;
            }
            id_to_epic.insert(entry.id, epic);
        }

        Ok((last_id, id_to_epic))
    }

    fn to_json(&self) -> Result<String, EpicRepositoryError> {
        let epics = self.id_to_epic.values();
        let entry_results = epics.map(EpicEntry::try_from);
        let entries = entry_results.collect::<Result<Vec<EpicEntry>, EpicRepositoryError>>()?;
        serde_json::to_string(&entries)
            .map_err(|e| EpicRepositoryError::UnexpectedError(Box::new(e)))
    }

    pub fn save(&self) -> Result<(), EpicRepositoryError> {
        let data = self.to_json()?;
        fs::write(&self.backing_filename, data)?;

        Ok(())
    }

    pub fn lookup(
        &self,
        epic_id: &models::Id,
    ) -> Result<Option<models::Epic>, EpicRepositoryError> {
        Ok(self.id_to_epic.get(epic_id).map(|epic| epic.clone()))
    }

    pub fn iter(&self) -> hash_map::Values<'_, models::Id, models::Epic> {
        self.id_to_epic.values()
    }

    pub fn insert_or_replace(
        &mut self,
        mut epic: models::Epic,
    ) -> Result<models::Id, EpicRepositoryError> {
        let id;
        (id, epic) = self.get_or_set_id(epic);

        self.id_to_epic.insert(id, epic);

        Ok(id)
    }

    fn inc_and_return_id(&mut self) -> models::Id {
        let id = self.last_id;

        self.last_id += 1;

        id
    }

    fn get_or_set_id(&mut self, epic: models::Epic) -> (models::Id, models::Epic) {
        match epic.get_id() {
            None => {
                let id = self.inc_and_return_id();
                (id, epic.with_id(id).unwrap()) // The epic does not have an ID.
            }
            Some(id) => (id, epic),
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

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    use crate::models;

    #[test]
    fn when_the_file_could_not_be_created_then_it_should_fail_to_open_with_io_error() {
        let result = EpicRepository::new("/forbidden".to_owned());

        match result {
            Err(EpicRepositoryError::IoError(..)) => (),
            _ => panic!("Unexpected result: {:?}", result),
        }
    }

    #[test]
    fn when_db_contents_are_invalid_then_it_fails_with_parse_error() {
        let mut tmpfile = tempfile::NamedTempFile::new().unwrap();
        let file_contents = r#"{ asdfasdfasdf }"#;
        write!(tmpfile, "{}", file_contents).unwrap();

        let result = EpicRepository::new(
            tmpfile
                .path()
                .to_str()
                .expect("failed to convert tmpfile path to str")
                .to_owned(),
        );

        match result {
            Err(EpicRepositoryError::ParseError(..)) => (),
            _ => panic!("Unexpected result: {:?}", result),
        }
    }

    #[test]
    fn when_the_db_is_empty_then_it_should_load() {
        let tmpfile = tempfile::NamedTempFile::new().unwrap();
        let filename = tmpfile
            .path()
            .to_str()
            .expect("failed to convert tmpfile path to str")
            .to_owned();

        let result = EpicRepository::new(filename);

        assert!(result.is_ok());
    }

    #[test]
    fn when_adding_an_epic_then_it_should_be_able_to_save() {
        let tmpfile = tempfile::NamedTempFile::new().unwrap();
        let filename = tmpfile
            .path()
            .to_str()
            .expect("failed to convert tmpfile path to str")
            .to_owned();
        let mut db = EpicRepository::new(filename.clone()).expect("Failed to parse empty file");
        let story = models::Story {
            description: "epic 1".to_owned(),
            status: models::StoryStatus::Open,
            assignee: "an assignee".to_owned(),
        };
        let mut epic = models::Epic::new("epic 1".to_owned());
        epic.add_story(story).expect("Failed to add story");
        let id = db.insert_or_replace(epic).expect("Failed to insert epic");

        let epic = db // TODO Not part of this test.
            .lookup(&id)
            .expect("Error on lookup epic which was just stored")
            .expect("Epic just added, not found");

        let write_result = db.save();

        let new_db = EpicRepository::new(filename).expect("Failed to read data file");
        let loaded_epic = new_db
            .lookup(&id)
            .expect("Failed to lookup epic")
            .expect("Epic not found");
        assert!(write_result.is_ok());
        assert_eq!(loaded_epic, epic);
    }
}
