//! Candidate list paging shared by the Win32 candidate window and the UILess
//! `ITfCandidateListUIElement`.

use kotoscope_protocol::CandidateWindow;

/// Candidates per page (selection keys 1-9).
pub const PAGE_SIZE: usize = 9;

#[derive(Debug, Clone, PartialEq)]
pub struct CandidateRow {
    /// Selection label shown before the candidate ('1'..'9').
    pub label: char,
    pub text: String,
    pub annotation: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CandidatePage {
    pub rows: Vec<CandidateRow>,
    pub page_index: usize,
    pub page_count: usize,
    /// Index of the selected row within `rows`.
    pub selected_row: usize,
    /// Index of the selected candidate in the whole list.
    pub selected: usize,
    pub total: usize,
}

/// Page containing the selected candidate, or `None` when there are no candidates.
pub fn page_of(win: &CandidateWindow) -> Option<CandidatePage> {
    let total = win.items.len();
    if total == 0 {
        return None;
    }
    let selected = (win.selected as usize).min(total - 1);
    let page_index = selected / PAGE_SIZE;
    let start = page_index * PAGE_SIZE;
    let rows = win.items[start..(start + PAGE_SIZE).min(total)]
        .iter()
        .enumerate()
        .map(|(i, c)| CandidateRow {
            label: char::from_digit(i as u32 + 1, 10).unwrap_or('?'),
            text: c.surface.clone(),
            annotation: c.annotation.clone(),
        })
        .collect();
    Some(CandidatePage {
        rows,
        page_index,
        page_count: total.div_ceil(PAGE_SIZE),
        selected_row: selected - start,
        selected,
        total,
    })
}

/// Start indexes of every page (for `ITfCandidateListUIElement::GetPageIndex`).
pub fn page_starts(total: usize) -> Vec<u32> {
    (0..total).step_by(PAGE_SIZE).map(|i| i as u32).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use kotoscope_protocol::CandidateDto;

    fn win(n: usize, selected: u32) -> CandidateWindow {
        CandidateWindow {
            items: (0..n)
                .map(|i| CandidateDto {
                    surface: format!("c{i}"),
                    reading: "r".into(),
                    annotation: (i == 0).then(|| "project".into()),
                    source: "test".into(),
                    score: 0.0,
                })
                .collect(),
            selected,
        }
    }

    #[test]
    fn first_page() {
        let p = page_of(&win(12, 2)).unwrap();
        assert_eq!(p.rows.len(), 9);
        assert_eq!(p.rows[0].label, '1');
        assert_eq!(p.rows[8].label, '9');
        assert_eq!(p.rows[0].annotation.as_deref(), Some("project"));
        assert_eq!((p.page_index, p.page_count, p.selected_row), (0, 2, 2));
    }

    #[test]
    fn second_page_follows_selection() {
        let p = page_of(&win(12, 10)).unwrap();
        assert_eq!(p.page_index, 1);
        assert_eq!(p.rows.len(), 3);
        assert_eq!(p.rows[0].text, "c9");
        assert_eq!(p.selected_row, 1);
    }

    #[test]
    fn out_of_range_selection_is_clamped_and_empty_is_none() {
        let p = page_of(&win(3, 99)).unwrap();
        assert_eq!(p.selected, 2);
        assert_eq!(page_of(&win(0, 0)), None);
    }

    #[test]
    fn page_start_indexes() {
        assert_eq!(page_starts(0), Vec::<u32>::new());
        assert_eq!(page_starts(9), vec![0]);
        assert_eq!(page_starts(19), vec![0, 9, 18]);
    }
}
