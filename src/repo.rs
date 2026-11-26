use std::collections::{HashMap, hash_map};
use std::error::Error;
use std::path::{Path, PathBuf};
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
            stories: epic.stories.iter().map(StoryEntry::from).collect(), // TODO Implicit from?
        })
    }
}

#[derive(Debug, Deserialize, Serialize)]
struct StoryEntry {
    description: String,
    status: models::StoryStatus,
    assignee: Option<String>,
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

impl From<StoryEntry> for models::Story {
    fn from(entry: StoryEntry) -> Self {
        models::Story {
            description: entry.description,
            status: entry.status,
            assignee: entry.assignee,
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum EpicRepositoryError {
    #[error(transparent)]
    DataError(#[from] models::EpicError),
    #[error("error related to backing file")]
    IoError(#[from] io::Error),
    #[error("corrupted contents of backing file")]
    ParseError(#[source] Box<dyn Error>),
    #[error("failed to serialize Epic: {:?}", .0)]
    SerializationError(String),
    #[error("{}", .0)]
    UnexpectedError(String, #[source] Box<dyn Error>),
}

#[derive(Debug)]
pub struct EpicRepository {
    backing_filename: PathBuf,
    id_to_epic: HashMap<models::Id, models::Epic>,
    last_id: models::Id,
}

impl EpicRepository {
    /**
     * Creates a repository from the backing file, or creates a new file for an empty repository.
     *
     * # Errors
     *
     * The file could not be read, written, or created.
     */
    pub fn new(backing_filename: &Path) -> Result<Self, EpicRepositoryError> {
        let backing_filename = backing_filename.to_owned();
        // Check file is usable as backing file.
        fs::File::options()
            .create(true)
            .read(true)
            .write(true)
            .truncate(false)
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
                epic.add_story(story_entry.into())?;
            }
            id_to_epic.insert(entry.id, epic);
        }

        Ok((last_id, id_to_epic))
    }

    fn to_json(&self) -> Result<String, EpicRepositoryError> {
        let epics = self.id_to_epic.values();
        let entry_results = epics.map(EpicEntry::try_from);
        let entries = entry_results.collect::<Result<Vec<EpicEntry>, EpicRepositoryError>>()?; // TODO How preserve iter?

        serde_json::to_string(&entries).map_err(|e| {
            EpicRepositoryError::UnexpectedError(
                format!("failed to serialize {} entries", entries.len()),
                Box::new(e),
            )
        })
    }

    /**
     * Saves the data in the repository to the backing file.
     *
     * # Errors
     *
     * Failure to write to the backing file.
     */
    pub fn save(&self) -> Result<(), EpicRepositoryError> {
        let data = self.to_json()?;
        fs::write(&self.backing_filename, data)?;

        Ok(())
    }

    /**
     * Returns a copy of an Epic from the repository, by Id.
     *
     * # Errors
     *
     * There was an error retrieving the Epic.
     */
    pub fn lookup(
        &self,
        epic_id: &models::Id,
    ) -> Result<Option<models::Epic>, EpicRepositoryError> {
        Ok(self.id_to_epic.get(epic_id).cloned())
    }

    #[must_use]
    pub fn iter(&self) -> hash_map::Values<'_, models::Id, models::Epic> {
        <&Self as IntoIterator>::into_iter(self)
    }

    /**
     * If the epic does not have an Id, then it's added.
     * Otherwise, it's replaced.
     *
     * # Errors
     *
     * The Epic could not be added, for some reason.
     */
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
        self.last_id += 1;

        self.last_id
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
    pub fn drop(&mut self, epic: models::Epic) {
        if let Some(id) = epic.get_id() {
            self.id_to_epic.remove(&id);
        }

        drop(epic); // For clippy.
    }
}

impl<'a> IntoIterator for &'a EpicRepository {
    type Item = &'a models::Epic;

    type IntoIter = hash_map::Values<'a, models::Id, models::Epic>;

    fn into_iter(self) -> Self::IntoIter {
        self.id_to_epic.values()
    }
}

#[cfg(test)]
mod tests {
    use std::{io::Write, path::Path};

    use super::*;

    use crate::models;

    fn create_repo(
        contents: &str,
    ) -> (
        tempfile::NamedTempFile,
        PathBuf,
        Result<EpicRepository, EpicRepositoryError>,
    ) {
        let mut tmpfile = tempfile::NamedTempFile::new().expect("Failed to create temp file");
        write!(tmpfile, "{}", contents).expect("Failed to write content to file");
        let path = tmpfile.path().to_owned();
        let repo_result = EpicRepository::new(&path);

        (tmpfile, path, repo_result)
    }

    #[test]
    fn when_the_file_could_not_be_created_then_it_should_fail_to_open_with_io_error() {
        let result = EpicRepository::new(Path::new("/forbidden"));

        match result {
            Err(EpicRepositoryError::IoError(..)) => (),
            _ => panic!("Unexpected result: {:?}", result),
        }
    }

    #[test]
    fn when_db_contents_are_invalid_then_it_fails_with_parse_error() {
        let (_, _, result) = create_repo("{ asdfasdfasdf }");

        match result {
            Err(EpicRepositoryError::ParseError(..)) => (),
            _ => panic!("Unexpected result: {:?}", result),
        }
    }

    #[test]
    fn when_the_db_is_empty_then_it_should_load() {
        let (_, _, result) = create_repo("");

        assert!(result.is_ok());
    }

    #[test]
    fn when_adding_an_epic_then_it_should_be_able_to_save() {
        let (_, filename, result) = create_repo("");
        let mut db = result.expect("Failed to parse empty file");
        let story = models::Story {
            description: "epic 1".to_owned(),
            status: models::StoryStatus::Open,
            assignee: Some("an assignee".to_owned()),
        };
        let mut epic = models::Epic::new("epic 1".to_owned());
        epic.add_story(story).expect("Failed to add story");
        let id = db.insert_or_replace(epic).expect("Failed to insert epic");
        let epic = db
            .lookup(&id)
            .expect("Error on lookup epic which was just stored")
            .expect("Epic just added, not found");

        let write_result = db.save();

        let new_db = EpicRepository::new(&filename).expect("Failed to read data file");
        let loaded_epic = new_db
            .lookup(&id)
            .expect("Failed to lookup epic")
            .expect("Epic not found");
        assert!(write_result.is_ok());
        assert_eq!(loaded_epic, epic);
    }

    #[test]
    fn when_adding_2_epics_then_it_can_load_both() {
        let (_, filename, result) = create_repo("");
        let mut db = result.expect("Failed to parse empty file");
        let story = models::Story {
            description: "epic 1".to_owned(),
            status: models::StoryStatus::Open,
            assignee: Some("an assignee".to_owned()),
        };
        let mut epic_1 = models::Epic::new("epic 1".to_owned());
        epic_1.add_story(story).expect("Failed to add story");
        let id_1 = db
            .insert_or_replace(epic_1)
            .expect("Failed to insert epic 1");
        let epic_1 = db
            .lookup(&id_1)
            .expect("Error on lookup epic 1 which was just stored")
            .expect("Epic 1, just added, not found");
        let epic_2 = models::Epic::new("epic 2".to_owned());
        let id_2 = db
            .insert_or_replace(epic_2)
            .expect("Failed to insert epic 2");
        let epic_2 = db
            .lookup(&id_2)
            .expect("Error on lookup epic 2 which was just stored")
            .expect("Epic 2, just added, not found");

        db.save().expect("Failed to save");

        assert_ne!(id_1, id_2);
        let new_db = EpicRepository::new(&filename).expect("Failed to read data file");
        let loaded_epic = new_db
            .lookup(&id_1)
            .expect("Failed to lookup epic 1")
            .expect("Epic 1 not found");
        assert_eq!(epic_1, loaded_epic);
        let loaded_epic = new_db
            .lookup(&id_2)
            .expect("Failed to lookup epic 2")
            .expect("Epic 2 not found");
        assert_eq!(epic_2, loaded_epic);
    }

    #[test]
    fn when_adding_a_second_epic_then_it_can_load_both() {
        let (_, filename, result) = create_repo("");
        let mut db = result.expect("Failed to parse empty file");
        let story = models::Story {
            description: "epic 1".to_owned(),
            status: models::StoryStatus::Open,
            assignee: Some("an assignee".to_owned()),
        };
        let mut epic_1 = models::Epic::new("epic 1".to_owned());
        epic_1.add_story(story).expect("Failed to add story");
        let id_1 = db
            .insert_or_replace(epic_1)
            .expect("Failed to insert epic 1");
        let epic_1 = db
            .lookup(&id_1)
            .expect("Error on lookup epic 1 which was just stored")
            .expect("Epic 1, just added, not found");
        db.save().expect("Failed to save with one epic");
        let mut db = EpicRepository::new(&filename).expect("Failed to load for the second time");
        let epic_2 = models::Epic::new("epic 2".to_owned());
        let id_2 = db
            .insert_or_replace(epic_2)
            .expect("Failed to insert epic 2");
        let epic_2 = db
            .lookup(&id_2)
            .expect("Error on lookup epic 2 which was just stored")
            .expect("Epic 2, just added, not found");

        db.save().expect("Failed to save the second time");

        assert_ne!(id_1, id_2);
        let new_db = EpicRepository::new(&filename).expect("Failed to load for the third time");
        let loaded_epic = new_db
            .lookup(&id_1)
            .expect("Failed to lookup epic 1")
            .expect("Epic 1 not found");
        assert_eq!(epic_1, loaded_epic);
        let loaded_epic = new_db
            .lookup(&id_2)
            .expect("Failed to lookup epic 2")
            .expect("Epic 2 not found");
        assert_eq!(epic_2, loaded_epic);
    }
}
