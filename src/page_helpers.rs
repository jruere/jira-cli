use std::error::Error;
use std::iter;
use std::num::NonZero;
use std::ops::Index;

use unicode_segmentation::UnicodeSegmentation;

use crate::models;

const ELLIPSIS: &str = "…";
const MIN_COL_WIDTH: NonZero<u8> = NonZero::new(3).unwrap();

fn get_column_string(width: NonZero<u8>, s: &str) -> String {
    let width: u8 = width.into();
    let grapheme_cluster_count = s.graphemes(true).count();
    let mut res: String;

    if grapheme_cluster_count > width as usize {
        res = s
            .graphemes(true)
            .take((width - 1) as usize)
            .chain(iter::once(ELLIPSIS))
            .collect();
    } else {
        res = s.to_owned();

        for _ in 0..(width as usize).saturating_sub(grapheme_cluster_count) {
            res.push(' '); // TODO See about format!("{s:<width$}").
        }
    }

    res
}
// TODO Ensure result has, at least, requested width.

// TODO Require at least one column.
pub fn calculate_column_widths<const N: usize>(
    soft_max_width: u8,
    header: &[&str; N],
    rows: &[Box<dyn Row<N>>],
) -> Result<[NonZero<u8>; N], Box<dyn Error>> {
    let mut widths: Vec<usize> = header
        .iter()
        .enumerate()
        .map(|(i, name)| {
            rows.iter()
                .map(|row| row[i].graphemes(true).count())
                .chain(iter::once(name.graphemes(true).count()))
                .max()
                .unwrap() // At least, there will be the header.
        })
        .collect();

    // Correct widths to fit in soft_max_width.
    let total_data_width: usize = widths.iter().sum();
    if total_data_width > soft_max_width as usize {
        let (widest_col_idx, &widest_col_width) = widths
            .iter()
            .enumerate()
            .max_by_key(|&(_, width)| width)
            .unwrap() // There must be a column so there's a value.
            ;
        if widest_col_width < soft_max_width as usize {
            todo!()
        } else {
            // To have the table fit, only the widest column is truncated.
            let truncated_col_width = widest_col_width
                .checked_sub(total_data_width.saturating_sub(soft_max_width as usize))
                .unwrap_or(MIN_COL_WIDTH.get() as usize);
            let truncated_widths: Vec<usize> = widths
                .iter()
                .take(widest_col_idx)
                .chain(iter::once(&truncated_col_width))
                .chain(widths.iter().skip(widest_col_idx + 1))
                .copied()
                .collect();
            widths = truncated_widths;
        }
    }

    let widths: Vec<NonZero<u8>> = widths
        .into_iter()
        .map(|cw| TryInto::<u8>::try_into(cw).and_then(TryInto::<NonZero<u8>>::try_into))
        .collect::<Result<Vec<_>, _>>()?;

    Ok(widths
        .try_into()
        .map_err(|_: Vec<NonZero<u8>>| "Wrong number of columns")?)
}

fn draw_table_title(width: NonZero<u8>, title: &str) -> String {
    let width = width.get() as usize;
    let title_sep = "-".repeat(width.saturating_sub(title.graphemes(true).count() + 2) / 2);
    let space = if title_sep.is_empty() { "" } else { " " };

    format!("{}{}{}{}{}\n", title_sep, space, title, space, title_sep)
}
// TODO Ensure result has requested width.

fn draw_table_row<const N: usize>(row: &[&str; N], column_widths: &[NonZero<u8>; N]) -> String {
    let mut buff = "| ".to_owned();

    for (name, col_width) in row.iter().zip(column_widths.iter()) {
        buff += &get_column_string(*col_width, name);
        buff += " | ";
    }

    buff.truncate(buff.len() - ' '.len_utf8()); // Last space.
    buff.push('\n');

    buff
}

fn draw_table_rows<'a, const N: usize>(
    rows: impl Iterator<Item = &'a Box<dyn Row<N>>>,
    column_widths: &[NonZero<u8>; N],
) -> String {
    let mut buff = String::new();

    for row in rows {
        buff += &draw_table_row(&row.as_array(), column_widths);
    }

    buff
}

// TODO Check the type system enforces arrays of same size.
pub fn draw_table<'a, const N: usize>(
    title: &str,
    column_widths: &[NonZero<u8>; N],
    header: &[&str; N],
    rows: impl Iterator<Item = &'a Box<dyn Row<N>>>,
) -> String {
    let total_col_width: usize = column_widths.iter().map(|cw| cw.get() as usize).sum();
    let width: u8 = (total_col_width + 3 * (column_widths.len() - 1) + 4)
        .try_into()
        .expect("Table width too large");
    let width: NonZero<u8> = width.try_into().expect("0 table width");

    let mut buff = draw_table_title(width, title);
    buff += &draw_table_row(header, column_widths);
    buff += &draw_table_rows(rows, column_widths);

    buff
}

// Row types.

// TODO Require at least one column. Maybe use kani?
// TODO Add constraint that N > 0.
// TODO Require Iterator, and drop `as_array`.
// TODO Use generic Row<N>?
pub trait Row<const N: usize>: Index<usize, Output = str> {
    fn as_array(&self) -> [&str; N];
}

impl From<&models::Epic> for Box<dyn Row<4>> {
    fn from(epic: &models::Epic) -> Self {
        Box::new(EpicRow::from(epic))
    }
}

impl From<&models::Story> for Box<dyn Row<3>> {
    fn from(story: &models::Story) -> Self {
        Box::new(StoryRow::from(story))
    }
}

struct EpicRow {
    id: String,
    desc: String,
    story_count: String,
    status: String,
}

impl Row<4> for EpicRow {
    fn as_array(&self) -> [&str; 4] {
        [
            self.id.as_str(),
            self.desc.as_str(),
            self.story_count.as_str(),
            self.status.as_str(),
        ]
    }
}

impl From<&models::Epic> for EpicRow {
    fn from(epic: &models::Epic) -> Self {
        EpicRow {
            id: epic.id().map_or(
                "?".to_owned(), // New/unsaved Epics.
                |id| id.to_string(),
            ),
            desc: epic.description.clone(),
            story_count: epic.stories.len().to_string(),
            status: epic.status().to_string(),
        }
    }
}

impl Index<usize> for EpicRow {
    type Output = str;

    fn index(&self, index: usize) -> &Self::Output {
        match index {
            0 => &self.id,
            1 => &self.desc,
            2 => &self.story_count,
            3 => &self.status,
            _ => panic!("Out of bounds"),
        }
    }
}

struct StoryRow {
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
            assignee: story.assignee.clone().unwrap_or('ø'.to_string()),
        }
    }
}

impl Index<usize> for StoryRow {
    type Output = str;

    fn index(&self, index: usize) -> &Self::Output {
        match index {
            0 => &self.desc,
            1 => &self.status,
            2 => &self.assignee,
            _ => panic!("Out of bounds"),
        }
    }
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
            let actual = get_column_string(4.try_into()?, &s);

            prop_assert_eq!(4, actual.graphemes(true).count());
            prop_assert_eq!(s, actual);
        }

        #[test]
        fn when_text_is_shorter_than_column_then_it_pads(len in 5..20u8) {
            let actual = get_column_string(len.try_into()?, "你好吗？");

            prop_assert_eq!(len as usize, actual.graphemes(true).count());
            prop_assert_eq!("你好吗？", actual.trim_end());
        }

        #[test]
        fn when_text_is_longer_than_column_then_it_truncates(s in col_text(5, 10)) {
            let actual = get_column_string(4.try_into()?, &s);

            prop_assert_eq!(4, actual.graphemes(true).count());
            prop_assert_eq!(
                s.graphemes(true).take(3).chain(ELLIPSIS.graphemes(true)).collect::<String>(),
                actual,
            );
        }
    }
}
