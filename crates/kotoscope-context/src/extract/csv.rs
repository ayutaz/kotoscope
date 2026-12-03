//! CSV / TSV extractor: header names and company / product / brand cells.
//!
//! Columns are classified by their header. Company, product and brand columns contribute
//! their cell values as `Organization` / `Product` / `Brand`. Columns that may hold personal
//! data (name, owner, contact, e-mail, phone, address...) are skipped entirely. Other text
//! cells go through the prose extractor.

use crate::candidate::{Candidate, Evidence};
use crate::extract::prose::extract_line;
use kotoscope_core::TermKind;

const ORG_HEADERS: &[&str] = &[
    "社名",
    "会社",
    "企業",
    "取引先",
    "法人",
    "組織",
    "団体",
    "メーカー",
    "company",
    "vendor",
    "organization",
    "organisation",
    "corporation",
    "partner",
    "supplier",
    "manufacturer",
    "maker",
];
const PRODUCT_HEADERS: &[&str] = &["商品", "製品", "プロダクト", "サービス名", "product"];
const BRAND_HEADERS: &[&str] = &["ブランド", "brand"];
const PERSONAL_HEADERS: &[&str] = &[
    "氏名",
    "名前",
    "担当",
    "作成者",
    "著者",
    "顧客",
    "連絡先",
    "電話",
    "住所",
    "メール",
    "name",
    "author",
    "owner",
    "assignee",
    "person",
    "contact",
    "user",
    "customer",
    "phone",
    "address",
    "mail",
    "tel",
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Column {
    Named(TermKind),
    Personal,
    Text,
}

fn classify(header: &str) -> Column {
    let h = header.to_lowercase();
    let has = |list: &[&str]| list.iter().any(|k| h.contains(k));
    if has(ORG_HEADERS) {
        Column::Named(TermKind::Organization)
    } else if has(PRODUCT_HEADERS) {
        Column::Named(TermKind::Product)
    } else if has(BRAND_HEADERS) {
        Column::Named(TermKind::Brand)
    } else if has(PERSONAL_HEADERS) {
        Column::Personal
    } else {
        Column::Text
    }
}

/// Extract candidates from CSV (or TSV when `rel_path` ends with `.tsv` or the header
/// line is tab-separated).
pub(crate) fn extract(text: &str, rel_path: &str, out: &mut Vec<Candidate>) -> Result<(), String> {
    let first = text.lines().next().unwrap_or("");
    let tsv = rel_path.to_ascii_lowercase().ends_with(".tsv")
        || (first.contains('\t') && !first.contains(','));
    let mut reader = ::csv::ReaderBuilder::new()
        .has_headers(false)
        .flexible(true)
        .delimiter(if tsv { b'\t' } else { b',' })
        .from_reader(text.as_bytes());
    let mut columns: Vec<Column> = Vec::new();
    for (row, record) in reader.records().enumerate() {
        let record = record.map_err(|e| format!("invalid CSV {rel_path}: {e}"))?;
        let line = record
            .position()
            .map(|p| p.line() as u32)
            .or(Some(row as u32 + 1));
        if row == 0 {
            for h in record.iter() {
                let h = h.trim();
                columns.push(classify(h));
                if !h.is_empty() {
                    let kind = if h.is_ascii() {
                        TermKind::Identifier
                    } else {
                        TermKind::BusinessTerm
                    };
                    out.push(Candidate::new(
                        h,
                        kind,
                        Evidence::CsvHeader,
                        line,
                        "csv_header",
                    ));
                }
            }
            continue;
        }
        for (k, cell) in record.iter().enumerate() {
            let cell = cell.trim();
            if cell.is_empty() {
                continue;
            }
            match columns.get(k).copied().unwrap_or(Column::Text) {
                Column::Named(kind) => {
                    if cell.chars().count() <= 40 {
                        out.push(Candidate::new(
                            cell,
                            kind,
                            Evidence::CsvCell,
                            line,
                            "csv_cell",
                        ));
                    }
                }
                Column::Personal => {}
                Column::Text => extract_line(cell, line, Evidence::Prose, "csv_cell", out),
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::candidate::test_util::*;
    use kotoscope_core::TermKind;

    const CSV: &str = "取引先名,商品名,ブランド,担当者,金額,備考\n株式会社ハナマル,ツバメ配送プラン,Tsubame,山田太郎,1000,Kubernetes 移行済み\nAcme Corp,Tsubame Cloud,,Jiro Suzuki,2000,\n";

    #[test]
    fn headers_and_name_columns() {
        let mut c = Vec::new();
        extract(CSV, "sales.csv", &mut c).expect("csv parses");
        assert!(has(&c, "取引先名", TermKind::BusinessTerm));
        assert!(has(&c, "株式会社ハナマル", TermKind::Organization));
        assert!(has(&c, "Acme Corp", TermKind::Organization));
        assert!(has(&c, "ツバメ配送プラン", TermKind::Product));
        assert!(has(&c, "Tsubame Cloud", TermKind::Product));
        assert!(has(&c, "Tsubame", TermKind::Brand));
        assert!(has_surface(&c, "Kubernetes"));
        assert!(!any_contains(&c, "山田"));
        assert!(!any_contains(&c, "Suzuki"));
        assert!(!any_contains(&c, "1000"));
    }

    #[test]
    fn tsv_is_supported() {
        let mut c = Vec::new();
        extract("会社名\t製品\nHanamaru\tShipNavi\n", "list.tsv", &mut c).expect("tsv");
        assert!(has(&c, "Hanamaru", TermKind::Organization));
        assert!(has(&c, "ShipNavi", TermKind::Product));
    }
}
