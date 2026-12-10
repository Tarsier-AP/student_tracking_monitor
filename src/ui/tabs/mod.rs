mod computers;
mod main;
mod queue;
mod students;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(super) enum Tab {
    Main,
    Students,
    #[default]
    Computers,
    Queue,
}

pub(crate) fn matches_search(name: &str, group: &str, query: &str) -> bool {
    let query = query.trim().to_lowercase();

    query.is_empty()
        || name.to_lowercase().contains(&query)
        || group.to_lowercase().contains(&query)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_search_is_case_insensitive_for_cyrillic() {
        assert!(matches_search("Иван Иванов", "ИС-21", "иВаН"));
    }

    #[test]
    fn matches_search_empty_query_matches_everything() {
        assert!(matches_search("Иван Иванов", "ИС-21", "   "));
    }

    #[test]
    fn matches_search_matches_group() {
        assert!(matches_search("Иван Иванов", "ИС-21", "ис-2"));
    }
}
