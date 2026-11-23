use unicode_segmentation::UnicodeSegmentation;

use crate::models;

const ELLIPSIS: &str = "…";
const ELLIPSIS_ARR: [&str; 1] = [ELLIPSIS];

fn get_column_string(width: usize, s: &str) -> String {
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
// TODO Ensure result has, at least, requested width.

// TODO Require at least one column.
pub fn calculate_column_widths<'a, const N: usize>(
    soft_max_width: usize,
    column_names: &[&str; N],
    rows: &[[&str; N]],
) -> [usize; N] {
    let mut widths: Vec<usize> = column_names
        .iter()
        .enumerate()
        .map(|(i, name)| {
            rows.iter()
                .map(|row| row[i].graphemes(true).count())
                .chain([name.graphemes(true).count()])
                .max()
                .unwrap()
        })
        .collect();

    // Correct widths to fit in soft_max_width.
    let total_data_width: usize = widths.iter().sum();
    if total_data_width > soft_max_width {
        let (widest_col_idx, &widest_col_width) = widths
            .iter()
            .enumerate()
            .max_by_key(|&(_, width)| *width)
            .unwrap() // There must be a column so there's a value.
            ;
        if widest_col_width < soft_max_width {
            todo!()
        } else {
            widths[widest_col_idx] -= total_data_width - soft_max_width;
        }
    }

    let mut res = [0; N];
    for i in 0..res.len() {
        res[i] = widths[i];
    }
    res
}

fn draw_table_title(width: usize, title: &str) -> Result<String, &'static str> {
    let title = format!(" {} ", title);

    // -2 for spaces around title.
    let title_sep = "-".repeat((width - title.len() - 2) / 2);

    Ok(format!("{} {} {}\n", title_sep, title, title_sep,))
}
// TODO Ensure result has requested width.

// TODO Require at least one column. Maybe use verus?
// TODO Check the type system enforces arrays of same size.
fn draw_table_row<const N: usize>(
    column_names: [&str; N],
    column_widths: [usize; N],
) -> Result<String, &'static str> {
    assert!(column_names.len() > 0);
    assert!(column_names.len() == column_widths.len());

    let mut buff = "| ".to_owned();

    for (name, col_width) in column_names.into_iter().zip(column_widths.iter()) {
        buff += &get_column_string(*col_width, name);
        buff += " | ";
    }

    buff.truncate(buff.len() - ' '.len_utf8()); // Last space.
    buff.push('\n');

    Ok(buff)
}

// TODO Require at least one column. Maybe use verus?
// TODO Check the type system enforces arrays of same size.
fn draw_table_rows<'a, const N: usize>(
    rows: impl IntoIterator<Item = [&'a str; N]>,
    column_widths: [usize; N],
) -> Result<String, &'static str> {
    let mut buff = String::new();

    for row in rows {
        buff += &draw_table_row(row, column_widths)?;
    }

    Ok(buff)
}

// TODO Require at least one column. Maybe use verus?
// TODO Check the type system enforces arrays of same size.
pub fn draw_table<'a, const N: usize>(
    title: &str,
    column_widths: [usize; N],
    column_names: [&str; N],
    rows: impl IntoIterator<Item = [&'a str; N]>,
) -> Result<String, &'static str> {
    let width = column_widths.iter().sum::<usize>() + 3 * (column_widths.len() - 1) + 4;

    let mut buff = draw_table_title(width, title)?;
    buff += &draw_table_row(column_names, column_widths)?;
    buff += &draw_table_rows(rows, column_widths)?;

    Ok(buff)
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


// Row types.
pub trait Row<const N: usize> {
    fn as_array(&self) -> [&str; N];
}

pub struct EpicRow {
    pub epic_id: String,
    pub epic_desc: String,
    pub epic_story_count: String,
    pub epic_status: String,
}

impl Row<4> for EpicRow {
    fn as_array(&self) -> [&str; 4] {
        [
            self.epic_id.as_str(),
            self.epic_desc.as_str(),
            self.epic_story_count.as_str(),
            self.epic_status.as_str(),
        ]
    }
}

impl From<&crate::models::Epic> for EpicRow {
    fn from(epic: &crate::models::Epic) -> Self {
        EpicRow {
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

pub struct StoryRow {
    desc: String,
    status: String,
    assignee: String,
}

impl Row<3> for StoryRow {
    fn as_array(&self) -> [&str; 3] {
        [
            self.desc.as_str(),
            self.status.as_str(),
            self.assignee.as_str(),
        ]
    }
}

impl From<&models::Story> for StoryRow {
    fn from(story: &models::Story) -> Self {
        StoryRow {
            desc: story.description.clone(),
            status: story.status.to_string(),
            assignee: story.assignee.clone(),
        }
    }
}
