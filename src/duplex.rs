use std::collections::BTreeSet;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DuplexPlan {
    pub selected_pages: Vec<u32>,
    pub first_pass_pages: Vec<u32>,
    pub second_pass_pages: Vec<u32>,
    pub first_pass_ranges: String,
    pub second_pass_ranges: String,
}

pub fn parse_page_selection(input: &str, total_pages: u32) -> Result<Vec<u32>, String> {
    if total_pages == 0 {
        return Err("The PDF appears to be empty".to_string());
    }

    let trimmed = input.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("all") {
        return Ok((1..=total_pages).collect());
    }

    let mut pages = BTreeSet::new();
    for part in trimmed.split(',') {
        let part = part.trim();
        if part.is_empty() {
            return Err("The page range contains an empty part".to_string());
        }

        let (start, end) = if let Some((start, end)) = part.split_once('-') {
            (parse_page(start)?, parse_page(end)?)
        } else {
            let page = parse_page(part)?;
            (page, page)
        };

        if start == 0 || end == 0 || start > end {
            return Err(format!("Invalid page range: {part}"));
        }
        if end > total_pages {
            return Err(format!(
                "The range {part} exceeds the PDF page count ({total_pages})"
            ));
        }

        pages.extend(start..=end);
    }

    if pages.is_empty() {
        Err("Select at least one page".to_string())
    } else {
        Ok(pages.into_iter().collect())
    }
}

fn parse_page(value: &str) -> Result<u32, String> {
    value
        .trim()
        .parse::<u32>()
        .map_err(|_| format!("Invalid page number: {}", value.trim()))
}

pub fn build_t510w_plan(selected_pages: Vec<u32>) -> Result<DuplexPlan, String> {
    if selected_pages.is_empty() {
        return Err("No pages to print".to_string());
    }

    // Brother's macOS T510W flow: first pass = even output positions in reverse,
    // second pass = odd output positions in normal order. Parity therefore belongs
    // to the selected output sequence, not necessarily to original PDF page numbers.
    let first_pass_pages = selected_pages
        .iter()
        .copied()
        .enumerate()
        .filter_map(|(index, page)| (index % 2 == 1).then_some(page))
        .collect::<Vec<_>>();
    let second_pass_pages = selected_pages
        .iter()
        .copied()
        .enumerate()
        .filter_map(|(index, page)| (index % 2 == 0).then_some(page))
        .collect::<Vec<_>>();

    Ok(DuplexPlan {
        selected_pages,
        first_pass_ranges: compact_ranges(&first_pass_pages),
        second_pass_ranges: compact_ranges(&second_pass_pages),
        first_pass_pages,
        second_pass_pages,
    })
}

pub fn compact_ranges(pages: &[u32]) -> String {
    if pages.is_empty() {
        return String::new();
    }

    let mut ranges = Vec::new();
    let mut start = pages[0];
    let mut previous = pages[0];

    for &page in &pages[1..] {
        if page == previous + 1 {
            previous = page;
            continue;
        }
        push_range(&mut ranges, start, previous);
        start = page;
        previous = page;
    }
    push_range(&mut ranges, start, previous);
    ranges.join(",")
}

fn push_range(ranges: &mut Vec<String>, start: u32, end: u32) {
    if start == end {
        ranges.push(start.to_string());
    } else {
        ranges.push(format!("{start}-{end}"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_empty_as_all_pages() {
        assert_eq!(parse_page_selection("", 4).unwrap(), vec![1, 2, 3, 4]);
    }

    #[test]
    fn parses_ranges_and_deduplicates() {
        assert_eq!(
            parse_page_selection("1-3, 3, 5", 8).unwrap(),
            vec![1, 2, 3, 5]
        );
    }

    #[test]
    fn rejects_out_of_bounds() {
        assert!(parse_page_selection("2-9", 8).is_err());
    }

    #[test]
    fn builds_brother_even_then_odd_plan() {
        let plan = build_t510w_plan((1..=10).collect()).unwrap();
        assert_eq!(plan.first_pass_pages, vec![2, 4, 6, 8, 10]);
        assert_eq!(plan.second_pass_pages, vec![1, 3, 5, 7, 9]);
        assert_eq!(plan.first_pass_ranges, "2,4,6,8,10");
        assert_eq!(plan.second_pass_ranges, "1,3,5,7,9");
    }

    #[test]
    fn odd_page_count_keeps_last_page_on_second_pass() {
        let plan = build_t510w_plan((1..=5).collect()).unwrap();
        assert_eq!(plan.first_pass_pages, vec![2, 4]);
        assert_eq!(plan.second_pass_pages, vec![1, 3, 5]);
    }

    #[test]
    fn single_page_skips_manual_duplex_first_pass() {
        let plan = build_t510w_plan(vec![1]).unwrap();
        assert!(plan.first_pass_pages.is_empty());
        assert_eq!(plan.second_pass_pages, vec![1]);
    }

    #[test]
    fn custom_selection_uses_output_position_parity() {
        let selected = parse_page_selection("3-8", 10).unwrap();
        let plan = build_t510w_plan(selected).unwrap();
        assert_eq!(plan.first_pass_pages, vec![4, 6, 8]);
        assert_eq!(plan.second_pass_pages, vec![3, 5, 7]);
    }

    #[test]
    fn compacts_ranges() {
        assert_eq!(compact_ranges(&[1, 2, 3, 5, 7, 8, 10]), "1-3,5,7-8,10");
    }
}
