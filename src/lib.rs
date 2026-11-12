pub mod models;
pub mod repo;

mod page_helpers {
    use unicode_segmentation::UnicodeSegmentation;

    const ELLIPSIS: &str = "…";
    const ELLIPSIS_ARR: [&str; 1] = [ELLIPSIS];

    pub fn get_column_string(width: usize, s: &str) -> String {
        let grapheme_cluster_count = s.graphemes(true).count();
        let mut res: String;

        if grapheme_cluster_count > width {
            res = s
                .graphemes(true)
                .take(width - 1)
                .chain(ELLIPSIS_ARR.into_iter())
                .collect();
        } else {
            res = s.to_owned();

            if width > grapheme_cluster_count {
                for _ in 0..(width - grapheme_cluster_count) {
                    res.push(' ');
                }
            }
        }

        res
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        use proptest::prelude::*;

        fn col_text(min: usize, max: usize) -> impl Strategy<Value = String> {
            // `prop_filter` needs a &str, so the regexp cannot be built dynamically.
            // A larger space is searched and then filtered down.

            assert!(min <= max);
            assert!(3 <= min);
            assert!(max <= 10);

            "\\PC{3, 15}".prop_filter("Take only the right num of graphemes.", move |s| {
                s.graphemes(true).count() >= min && s.graphemes(true).count() <= max
            })
        }

        proptest! {
            #[test]
            fn when_text_is_as_wide_as_column_then_it_does_not_pad(s in col_text(4, 4)) {
                let actual = get_column_string(4, &s);

                prop_assert_eq!(4, actual.graphemes(true).count());
                prop_assert_eq!(s, actual);
            }

            #[test]
            fn when_text_is_shorter_than_column_then_it_pads(len in 5usize..20) {
                let actual = get_column_string(len, "你好吗？");

                prop_assert_eq!(len, actual.graphemes(true).count());
                prop_assert_eq!("你好吗？", actual.trim_end());
            }

            #[test]
            fn when_text_is_longer_than_column_then_it_truncates(s in col_text(5, 10)) {
                let actual = get_column_string(4, &s);

                prop_assert_eq!(4, actual.graphemes(true).count());
                prop_assert_eq!(
                    s.graphemes(true).take(3).chain(ELLIPSIS.graphemes(true)).collect::<String>(),
                    actual,
                );
            }
        }
    }
}

pub mod ui {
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
                "c" => Ok(Some(Box::new(NewEpicPage { repo: self.repo }))),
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

    struct NewEpicPage {
        repo: repo::EpicRepository,
    }

    impl Page for NewEpicPage {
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
}
