// #region Imports

use std::collections::HashMap;
use std::sync::LazyLock;

// #endregion


// #region Variables

/// Domain-specific synonym table for Power BI, DAX, and Tabular Editor.
///
/// Maps common natural-language phrases to their technical equivalents
/// (and vice versa) so that lexical search can bridge vocabulary gaps
/// like "remove filters" -> "REMOVEFILTERS".
static SYNONYM_TABLE: LazyLock<HashMap<&'static str, Vec<&'static str>>> = LazyLock::new(|| {
    let pairs: Vec<(&str, &[&str])> = vec![
        // DAX functions -- natural language to function names
        ("remove filters", &["removefilters", "clear filters"]),
        ("removefilters", &["remove filters", "clear filters"]),
        ("clear filters", &["removefilters", "remove filters"]),
        ("calculate", &["filter context", "context transition"]),
        ("filter context", &["calculate", "context transition"]),
        ("context transition", &["calculate", "filter context"]),
        ("sum columns", &["sumx", "sum"]),
        ("count rows", &["countrows", "count"]),
        ("countrows", &["count rows"]),
        ("related table", &["relatedtable", "expanded table"]),
        ("relatedtable", &["related table", "expanded table"]),
        ("time intelligence", &["dateadd", "datesytd", "totalytd", "sameperiodlastyear"]),
        ("year to date", &["datesytd", "totalytd", "ytd"]),
        ("ytd", &["datesytd", "totalytd", "year to date"]),
        ("datesytd", &["year to date", "ytd"]),
        ("totalytd", &["year to date", "ytd"]),
        ("sameperiodlastyear", &["same period last year", "prior year"]),
        ("same period last year", &["sameperiodlastyear", "prior year"]),
        ("prior year", &["sameperiodlastyear", "same period last year"]),
        ("dateadd", &["date add", "shift date", "offset date"]),
        ("if condition", &["if", "switch"]),
        ("switch", &["if", "conditional"]),
        ("lookup value", &["lookupvalue", "vlookup"]),
        ("lookupvalue", &["lookup value"]),
        ("summarize", &["group by", "summarizecolumns"]),
        ("summarizecolumns", &["summarize columns", "group by"]),
        ("group by", &["summarize", "summarizecolumns", "groupby"]),
        ("groupby", &["group by", "summarize"]),
        ("all except", &["allexcept"]),
        ("allexcept", &["all except"]),
        ("all selected", &["allselected"]),
        ("allselected", &["all selected"]),
        ("distinct count", &["distinctcount", "unique count"]),
        ("distinctcount", &["distinct count", "unique count"]),
        ("unique count", &["distinctcount", "distinct count"]),
        ("generate", &["crossjoin", "cross join"]),
        ("crossjoin", &["cross join", "cartesian"]),
        ("cross join", &["crossjoin", "cartesian"]),
        ("blank", &["isblank", "empty", "null"]),
        ("isblank", &["blank", "is blank", "null check"]),
        ("error handling", &["iferror", "iserror"]),
        ("iferror", &["error handling", "if error"]),
        ("iserror", &["error handling", "is error"]),
        ("divide", &["safe divide", "division"]),
        ("safe divide", &["divide"]),
        ("treatas", &["treat as", "virtual relationship"]),
        ("treat as", &["treatas", "virtual relationship"]),
        ("virtual relationship", &["treatas", "treat as"]),
        ("userelationship", &["use relationship", "activate relationship"]),
        ("use relationship", &["userelationship", "activate relationship"]),
        ("activate relationship", &["userelationship"]),
        ("selectedvalue", &["selected value", "single selection"]),
        ("selected value", &["selectedvalue"]),
        ("hasonevalue", &["has one value", "single value"]),
        ("has one value", &["hasonevalue"]),
        ("rankx", &["rank", "ranking"]),
        ("rank", &["rankx", "ranking"]),
        ("topn", &["top n", "top rows"]),
        ("top n", &["topn"]),
        ("earlier", &["row context", "nested row context"]),
        ("row context", &["earlier", "iterator"]),
        ("iterator", &["iteratorx", "row context", "sumx", "averagex", "maxx", "minx"]),
        ("keepfilters", &["keep filters", "preserve filters"]),
        ("keep filters", &["keepfilters"]),
        ("values", &["distinct values", "column values"]),
        ("addcolumns", &["add columns", "extend table"]),
        ("add columns", &["addcolumns"]),
        ("selectcolumns", &["select columns", "project columns"]),
        ("select columns", &["selectcolumns"]),
        ("concatenate", &["concatenatex", "combine text", "join text"]),
        ("concatenatex", &["concatenate text", "join strings"]),
        ("format", &["format function", "number format", "date format"]),
        ("var", &["variable", "variables"]),
        ("variable", &["var"]),

        // Tabular Editor concepts
        ("best practice", &["bpa", "best practice analyzer", "best practices"]),
        ("bpa", &["best practice analyzer", "best practice"]),
        ("best practice analyzer", &["bpa", "best practice"]),
        ("workspace mode", &["workspace database", "development mode"]),
        ("workspace database", &["workspace mode"]),
        ("macro", &["macros", "c# script", "csharp script"]),
        ("c# script", &["csharp script", "macro", "scripting"]),
        ("csharp script", &["c# script", "macro"]),
        ("deployment", &["deploy", "publish"]),
        ("publish", &["deploy", "deployment"]),
        ("tmuo", &["user options", "tabular editor options"]),
        ("user options", &["tmuo", "preferences"]),
        ("tmdl", &["tabular model definition", "model definition"]),
        ("tabular model definition", &["tmdl"]),

        // Power BI concepts
        ("incremental refresh", &["incremental", "partition refresh"]),
        ("partition refresh", &["incremental refresh"]),
        ("direct lake", &["directlake", "lakehouse model"]),
        ("directlake", &["direct lake"]),
        ("import mode", &["import", "in-memory"]),
        ("directquery", &["direct query", "live connection"]),
        ("direct query", &["directquery", "live connection"]),
        ("live connection", &["directquery", "direct query"]),
        ("rls", &["row level security", "row-level security"]),
        ("row level security", &["rls"]),
        ("ols", &["object level security", "object-level security"]),
        ("object level security", &["ols"]),
        ("calculation group", &["calculation groups", "calc group"]),
        ("calc group", &["calculation group", "calculation groups"]),
        ("measure", &["measures", "dax measure"]),
        ("calculated column", &["calculated columns", "calc column"]),
        ("calculated table", &["calculated tables", "calc table"]),
        ("relationship", &["relationships", "model relationship"]),
        ("star schema", &["dimensional model", "fact dimension"]),
        ("dimensional model", &["star schema"]),
        ("aggregation", &["aggregations", "agg", "composite model"]),
        ("composite model", &["aggregation", "aggregations"]),
    ];

    let mut map = HashMap::with_capacity(pairs.len());
    for (key, values) in pairs {
        map.insert(key, values.to_vec());
    }
    map
});

// #endregion


// #region Functions

/// Split a PascalCase or camelCase string into lowercase words.
///
/// Decomposes identifiers like "REMOVEFILTERS" or "SummarizeColumns"
/// into individual tokens for matching against natural-language queries.
/// Handles transitions between uppercase runs (acronyms) and mixed case.
///
/// Returns an empty vec if the input has no case boundaries to split on.
pub fn split_pascal_case(s: &str) -> Vec<String> {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() < 2 {
        return vec![];
    }

    let mut words: Vec<String> = Vec::new();
    let mut current = String::new();

    for i in 0..chars.len() {
        let c = chars[i];
        if !c.is_alphabetic() {
            if !current.is_empty() {
                words.push(std::mem::take(&mut current));
            }
            continue;
        }

        if i > 0 && c.is_uppercase() {
            let prev = chars[i - 1];
            let next_lower = chars.get(i + 1).map(|n| n.is_lowercase()).unwrap_or(false);

            // Split before: lowercase->uppercase or end-of-acronym (UPPERCase -> UPPER + Case)
            if prev.is_lowercase() || (prev.is_uppercase() && next_lower && current.len() > 1) {
                if !current.is_empty() {
                    words.push(std::mem::take(&mut current));
                }
            }
        }

        current.push(c.to_lowercase().next().unwrap_or(c));
    }

    if !current.is_empty() {
        words.push(current);
    }

    // Only return if we actually split something
    if words.len() > 1 {
        words
    } else {
        vec![]
    }
}


/// Expand a list of query terms with synonyms and PascalCase decomposition.
///
/// For each input term and each consecutive bigram, checks the synonym table
/// and adds any matching expansions. Also decomposes PascalCase tokens into
/// component words. Returns the original terms plus all expansions (deduplicated).
pub fn expand_query(terms: &[String]) -> Vec<String> {
    let mut expanded: Vec<String> = terms.to_vec();

    // Check individual terms
    for term in terms {
        // Synonym lookup
        if let Some(synonyms) = SYNONYM_TABLE.get(term.as_str()) {
            for syn in synonyms {
                for word in syn.split_whitespace() {
                    let w = word.to_lowercase();
                    if !expanded.contains(&w) {
                        expanded.push(w);
                    }
                }
            }
        }

        // PascalCase decomposition
        let parts = split_pascal_case(term);
        for part in parts {
            if !expanded.contains(&part) {
                expanded.push(part);
            }
        }
    }

    // Check consecutive bigrams (e.g., "remove" + "filters" -> "remove filters")
    for window in terms.windows(2) {
        let bigram = format!("{} {}", window[0], window[1]);
        if let Some(synonyms) = SYNONYM_TABLE.get(bigram.as_str()) {
            for syn in synonyms {
                for word in syn.split_whitespace() {
                    let w = word.to_lowercase();
                    if !expanded.contains(&w) {
                        expanded.push(w);
                    }
                }
            }
        }
    }

    expanded
}

// #endregion


// #region Tests

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_split_pascal_case_standard() {
        assert_eq!(split_pascal_case("SummarizeColumns"), vec!["summarize", "columns"]);
    }

    #[test]
    fn test_split_pascal_case_all_caps() {
        // All-caps has no case boundaries to split on; returns empty
        assert_eq!(split_pascal_case("REMOVEFILTERS"), Vec::<String>::new());
    }

    #[test]
    fn test_split_pascal_case_mixed() {
        assert_eq!(split_pascal_case("AddColumns"), vec!["add", "columns"]);
    }

    #[test]
    fn test_split_pascal_case_acronym_boundary() {
        assert_eq!(split_pascal_case("XMLParser"), vec!["xml", "parser"]);
    }

    #[test]
    fn test_split_pascal_case_single_word() {
        assert_eq!(split_pascal_case("calculate"), Vec::<String>::new());
    }

    #[test]
    fn test_expand_query_synonym() {
        let terms = vec!["remove".to_string(), "filters".to_string()];
        let expanded = expand_query(&terms);
        assert!(expanded.contains(&"removefilters".to_string()),
            "expected 'removefilters' in expanded: {:?}", expanded);
    }

    #[test]
    fn test_expand_query_single_term_synonym() {
        let terms = vec!["bpa".to_string()];
        let expanded = expand_query(&terms);
        assert!(expanded.contains(&"best".to_string()),
            "expected 'best' from 'best practice analyzer' in expanded: {:?}", expanded);
    }

    #[test]
    fn test_expand_query_no_synonym() {
        let terms = vec!["xyzzy".to_string()];
        let expanded = expand_query(&terms);
        assert_eq!(expanded, vec!["xyzzy".to_string()]);
    }

    #[test]
    fn test_expand_query_preserves_original() {
        let terms = vec!["calculate".to_string()];
        let expanded = expand_query(&terms);
        assert!(expanded.contains(&"calculate".to_string()));
    }
}

// #endregion
