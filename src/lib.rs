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

        proptest! {
            #[test]
            fn when_text_is_as_wide_as_column_then_it_does_not_pad(s in "\\PC{4}") {
                let actual = get_column_string(4, &s);

                prop_assert_eq!(4, actual.graphemes(true).count());
                // TODO proptest does not produce the correct number of graphemes.
                let s_chars = s.chars().count();
                prop_assert_eq!(s, actual.chars().take(s_chars).collect::<String>());
            }

            #[test]
            fn when_text_is_shorter_than_column_then_it_pads(len in 5usize..20) {
                let actual = get_column_string(len, "你好吗？");

                prop_assert_eq!(len, actual.graphemes(true).count());
                prop_assert_eq!("你好吗？", actual.trim_end());
            }

            #[test]
            fn when_text_is_longer_than_column_then_it_truncates(
                s in "\\PC{5,}".prop_filter(
                    "Regexp produces 5 or more chars, but we need graphemes.",
                    |s| s.graphemes(true).count() > 4
                ),
            ) {
                let actual = get_column_string(4, &s);

                assert!(s.graphemes(true).count() > 4);
                prop_assert_eq!(4, actual.graphemes(true).count());
                prop_assert_eq!(
                    s.graphemes(true).take(3).chain(ELLIPSIS.graphemes(true)).collect::<String>(),
                    actual,
                );
            }
        }
    }
}

mod ui {
    use std::error::Error;

    use crate::repo;

    enum Action {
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

    pub struct Pages {
        repo: repo::EpicRepository,
    }

    impl Pages {
        /***
         * Renders the page to standard out and renders a list of actions users
         * can take (ex: navigate to epic detail page, create story, delete
         * epic, etc.)
         */
        pub fn draw_page() -> String {
            todo!()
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
