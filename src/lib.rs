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
    use std::error::Error;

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

    pub enum Action {
        CreateEpic,
        UpdateEpic,
        DeleteEpic,

        OpenEpic,
        BackToEpics,

        CreateStory,
        UpdateStory,
        DeleteStory,

        OpenStory,
        BackToStories,

        Quit,
    }

    enum Page {
        Main,

        EpicView(models::Epic),
        EpicCreate,
        EpicEdit(models::Epic),

        StoryView(models::Epic, models::Story),
        StoryCreate(models::Epic, models::Story),
        StoryEdit(models::Epic, models::Story),
    }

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
                    .unwrap_or("?".to_owned()),
                epic_desc: epic.description.clone(),
                epic_story_count: epic.stories.len().to_string(),
                epic_status: epic.status().to_string(),
            }
        }
    }

    pub struct Pages {
        current_page: Page,
        repo: repo::EpicRepository,
    }

    impl Pages {
        pub fn new(repo: repo::EpicRepository) -> Self {
            Self { current_page: Page::Main, repo }
        }

        /***
         * Renders the page to standard out and renders a list of actions users
         * can take (ex: navigate to epic detail page, create story, delete
         * epic, etc.)
         */
        pub fn draw_page(&self) -> String {
            match &self.current_page {
                Page::Main => self.draw_main(),
                Page::EpicView(epic) => todo!(),
                Page::EpicCreate => todo!(),
                Page::EpicEdit(epic) => todo!(),
                Page::StoryView(epic, story) => todo!(),
                Page::StoryCreate(epic, story) => todo!(),
                Page::StoryEdit(epic, story) => todo!(),
            }
        }

        fn draw_main(&self) -> String {
            // Compile time constant, but no idea how to calculate at compile time.
            let max_epic_state_width: usize = models::EpicStatus::iter()
                .map(|item| item.to_string().graphemes(true).count())
                .max()
                .unwrap();
            const VIEWPORT_WIDTH: usize = 70;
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
                    VIEWPORT_WIDTH.checked_sub(
                        max_epic_id_width
                        + max_epic_story_count_width
                        + max_epic_state_width
                        + 3 * 3
                        + 2 * 2
                    ).unwrap_or(COLUMN_EPIC_DESC_MIN_WIDTH),
                    COLUMN_EPIC_DESC,
                ),
                get_column_string(max_epic_story_count_width, COLUMN_EPIC_STORY_COUNT),
                get_column_string(max_epic_state_width, COLUMN_EPIC_STATE),
                separator,
            );

            for row in &rows {
                buff.push_str(&format!(
                    "| {} | {} | {} | {} |\n", // TODO Why can't extract into const?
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

            buff
        }

        /***
         * Handles user input and potentially producing an action.
         * The return type is Result<Option<Action>> because this function call
         * can fail. If it doesn't fail then it can optionally return an
         * action. Returning None means that the user input was invalid.
         */
        pub fn handle_input(input: char) -> Result<Option<Action>, Box<dyn Error>> {
            todo!()
        }
    }
}
