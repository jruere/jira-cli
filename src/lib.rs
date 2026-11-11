pub mod models;
pub mod repo;

mod page_helpers {
    use unicode_segmentation::UnicodeSegmentation;

    const ELLIPSIS: char = '…';

    pub fn get_column_string(width: usize, s: &str) -> String {
        let grapheme_cluster_count = s.graphemes(true).count();
        let keep_count = if grapheme_cluster_count > width { width - 1 } else { grapheme_cluster_count };
        let mut res: String = s.graphemes(true).take(keep_count).collect();

        if width > grapheme_cluster_count {
            for _ in 0..(width - grapheme_cluster_count) {
                res.push(' ');
            }
        } else if width == grapheme_cluster_count {
            // It's fine.
        } else {
            // It was truncated.
            res.push(ELLIPSIS);
        }

        res
    }

    #[cfg(test)]
    mod tests {  // TODO Add fuzz testing.
        use super::*;

        #[test]
        fn when_text_as_wide_as_column_then_it_does_not_pad() {
            let actual = get_column_string(4, "你好吗？");

            assert_eq!(4, actual.graphemes(true).count());
            assert_eq!("你好吗？", actual);
        }

        #[test]
        fn when_text_is_shorter_than_column_then_it_pads() {
            let actual = get_column_string(5, "你好吗？");

            assert_eq!(5, actual.graphemes(true).count());
            assert_eq!("你好吗？ ", actual);
        }

        #[test]
        fn when_text_is_longer_than_column_then_it_truncates() {
            let actual = get_column_string(3, "你好吗？");

            assert_eq!(3, actual.graphemes(true).count());
            assert_eq!("你好…", actual);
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
