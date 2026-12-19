//! Reading the guide's spreadsheets.
//!
//! Every CSV has two header rows: row 0 groups the columns ("HL7 v2",
//! "Condition (IF True)", "HL7 FHIR", "Comments") and sometimes carries
//! stray text in its first cell; row 1 names them. The names vary from
//! file to file (`Display Sequence` for `Sort Order`, `Cardinality -
//! Minimum`, `Computable - ANTLR`, a missing `Assignment` column, a blank
//! v2 half in AL1, five layouts of concept map), so columns are found by
//! name, through aliases, and never by position. A name no alias knows
//! stops the import: a new layout upstream must be looked at, not guessed.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::{bail, Context, Result};

use crate::model::MapKind;

/// Logical column names. Overrides address cells by these.
pub mod col {
    pub const SORT: &str = "sort";
    pub const IDENTIFIER: &str = "identifier";
    pub const SYNTAX: &str = "syntax";
    pub const NAME: &str = "name";
    pub const V2_TYPE: &str = "v2_type";
    pub const MIN: &str = "min";
    pub const MAX: &str = "max";
    pub const ANTLR: &str = "condition";
    pub const FHIRPATH: &str = "fhirpath";
    pub const NARRATIVE: &str = "narrative";
    pub const TARGET: &str = "target";
    pub const SEGMENT_MAP: &str = "segment_map";
    pub const REFERENCES: &str = "references";
    pub const ATTRIBUTE: &str = "attribute";
    pub const EXTENSION: &str = "extension";
    pub const FHIR_TYPE: &str = "fhir_type";
    pub const FHIR_MIN: &str = "fhir_min";
    pub const FHIR_MAX: &str = "fhir_max";
    pub const DT_MAP: &str = "datatype_map";
    pub const VOCAB: &str = "vocabulary";
    pub const ASSIGNMENT: &str = "assignment";
    pub const COMMENTS: &str = "comments";
    pub const CODE: &str = "code";
    pub const TEXT: &str = "text";
    pub const SYSTEM: &str = "system";
    pub const FHIR_CODE: &str = "fhir_code";
    pub const UNNAMED: &str = "unnamed";
    pub const DISPLAY: &str = "display";
    pub const FHIR_SYSTEM: &str = "fhir_system";
}

/// One map, as read.
#[derive(Debug, Clone)]
pub struct Sheet {
    pub kind: MapKind,
    /// The map's name, from the file name: `PID[Patient]`.
    pub name: String,
    pub file: String,
    pub rows: Vec<RawRow>,
    /// Header names that needed an alias or a positional fallback, for the
    /// report.
    pub header_variants: Vec<String>,
}

/// One data row: cell values by logical column, trimmed. Empty cells are
/// left out.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RawRow {
    /// Line the record starts on in the CSV file (1-based). For a row an
    /// override adds, the line it follows.
    pub line: u64,
    /// 0 for a row of the guide; k for the k-th row an override adds after
    /// `line`.
    pub added: u32,
    pub cells: BTreeMap<&'static str, String>,
}

impl RawRow {
    pub fn get(&self, column: &str) -> Option<&str> {
        self.cells.get(column).map(String::as_str).filter(|s| !s.is_empty())
    }

    pub fn is_empty(&self) -> bool {
        self.cells.values().all(|v| v.is_empty())
    }
}

/// The map name a file holds: `HL7 Segment - FHIR R4_ PID[Patient] - PID.csv`
/// → `PID[Patient]`, `HL7 Concept Map_ AdministrativeSex - Sheet1.csv` →
/// `AdministrativeSex`.
pub fn map_name_from_file(kind: MapKind, file: &str) -> Option<String> {
    let stem = file.strip_suffix(".csv")?;
    let rest = match kind {
        MapKind::Message => stem.strip_prefix("HL7 Message - FHIR R4_ ")?,
        MapKind::Segment => stem.strip_prefix("HL7 Segment - FHIR R4_ ")?,
        MapKind::Datatype => stem.strip_prefix("HL7 Data Type - FHIR R4_ ")?,
        MapKind::Vocab => stem.strip_prefix("HL7 Concept Map_ ")?,
    };
    // The sheet name follows the last " - ": " - Sheet1", " - PID", " - R4".
    let (name, _sheet) = rest.rsplit_once(" - ")?;
    let name = name.trim();
    (!name.is_empty()).then(|| name.to_string())
}

/// Read one CSV file.
pub fn read_sheet(kind: MapKind, path: &Path) -> Result<Sheet> {
    let file = path.file_name().and_then(|f| f.to_str()).context("file name is not UTF-8")?.to_string();
    let name = map_name_from_file(kind, &file).with_context(|| format!("{file}: cannot tell the map name"))?;
    let text = std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    parse_sheet(kind, &name, &file, &text)
}

/// Parse the text of one CSV file.
pub fn parse_sheet(kind: MapKind, name: &str, file: &str, text: &str) -> Result<Sheet> {
    let mut reader = csv::ReaderBuilder::new().has_headers(false).flexible(true).from_reader(text.as_bytes());
    let mut records = Vec::new();
    // The physical line a record starts on, as an editor or `grep -n`
    // shows it: counted from the record's byte offset, since the reader's
    // own line count does not agree once a quoted cell spans lines.
    let (mut counted_to, mut line) = (0usize, 1u64);
    for rec in reader.records() {
        let rec = rec.with_context(|| format!("{file}: malformed CSV"))?;
        let mut start = rec.position().map(|p| p.byte() as usize).unwrap_or(counted_to).min(text.len());
        // In a CRLF file the reader places a record at the `\n` ending the
        // line before it; a record never starts with a line break.
        while start < text.len() && matches!(text.as_bytes()[start], b'\r' | b'\n') {
            start += 1;
        }
        line += text.as_bytes()[counted_to..start].iter().filter(|&&b| b == b'\n').count() as u64;
        counted_to = start;
        records.push((line, rec.iter().map(str::to_string).collect::<Vec<_>>()));
    }
    if records.len() < 2 {
        bail!("{file}: fewer than two header rows");
    }
    let group_row = &records[0].1;
    let header_row = &records[1].1;
    let (columns, header_variants) = match kind {
        MapKind::Message => message_columns(header_row, group_row),
        MapKind::Segment | MapKind::Datatype => row_map_columns(header_row, group_row),
        MapKind::Vocab => concept_map_columns(header_row, group_row),
    }
    .with_context(|| format!("{file}: unknown header layout"))?;

    let mut rows = Vec::new();
    for (line, cells) in records.into_iter().skip(2) {
        let mut row = RawRow { line, added: 0, cells: BTreeMap::new() };
        for (i, value) in cells.iter().enumerate() {
            let value = value.trim();
            if value.is_empty() {
                continue;
            }
            match columns.get(i).copied().flatten() {
                Some(logical) => {
                    row.cells.insert(logical, value.to_string());
                }
                // A value under no header: rows longer than the header
                // only ever carry spreadsheet residue (seen: none in
                // 1.0.0); keep it visible rather than silently lose it.
                None => {
                    row.cells.insert("unlabelled", value.to_string());
                }
            }
        }
        if !row.is_empty() {
            rows.push(row);
        }
    }
    Ok(Sheet { kind, name: name.to_string(), file: file.to_string(), rows, header_variants })
}

fn norm(h: &str) -> String {
    h.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The column under the "Comments" group header, if any.
fn comments_index(group_row: &[String]) -> Option<usize> {
    group_row.iter().position(|h| norm(h).eq_ignore_ascii_case("Comments"))
}

type Columns = Vec<Option<&'static str>>;

fn message_columns(header: &[String], group: &[String]) -> Result<(Columns, Vec<String>)> {
    let mut out = vec![None; header.len().max(group.len())];
    let comments = comments_index(group);
    for (i, h) in header.iter().enumerate() {
        let logical = match norm(h).as_str() {
            "Sort Order" => col::SORT,
            "Identifier" => col::IDENTIFIER,
            "Syntax" => col::SYNTAX,
            "Name" => col::NAME,
            "Cardinality - Min" => col::MIN,
            "Cardinality - Max" => col::MAX,
            "Computable ANTLR" => col::ANTLR,
            "Computable FHIRPath" => col::FHIRPATH,
            "Narrative" => col::NARRATIVE,
            "Primary Target" => col::TARGET,
            "Segment Map" => col::SEGMENT_MAP,
            "References" => col::REFERENCES,
            "" if Some(i) == comments => col::COMMENTS,
            "" => continue,
            other => bail!("message map column {other:?}"),
        };
        out[i] = Some(logical);
    }
    Ok((out, Vec::new()))
}

fn row_map_columns(header: &[String], group: &[String]) -> Result<(Columns, Vec<String>)> {
    let mut out = vec![None; header.len().max(group.len())];
    let mut variants = Vec::new();
    let attr = header
        .iter()
        .position(|h| norm(h).starts_with("FHIR Attribute"))
        .context("no FHIR Attribute column")?;
    if norm(&header[attr]) != "FHIR Attribute" {
        variants.push(format!("{:?} read as \"FHIR Attribute\"", norm(&header[attr])));
    }
    // The v2 half. AL1[AllergyIntolerance] leaves its names blank; the
    // order is the same in every other file, so it is taken by position.
    let v2_names = &header[..attr];
    let v2_blank = v2_names.iter().take(6).all(|h| norm(h).is_empty());
    for (i, h) in v2_names.iter().enumerate() {
        let n = norm(h);
        let logical = match n.as_str() {
            "Sort Order" => col::SORT,
            "Display Sequence" => {
                variants.push("\"Display Sequence\" read as \"Sort Order\"".into());
                col::SORT
            }
            "Identifier" => col::IDENTIFIER,
            "Name" => col::NAME,
            "Data Type" => col::V2_TYPE,
            "Cardinality - Min" => col::MIN,
            "Cardinality - Max" => col::MAX,
            "Cardinality - Minimum" => {
                variants.push("\"Cardinality - Minimum\" read as \"Cardinality - Min\"".into());
                col::MIN
            }
            "Cardinality - Maximum" => {
                variants.push("\"Cardinality - Maximum\" read as \"Cardinality - Max\"".into());
                col::MAX
            }
            "Computable ANTLR" => col::ANTLR,
            "Computable - ANTLR" => {
                variants.push("\"Computable - ANTLR\" read as \"Computable ANTLR\"".into());
                col::ANTLR
            }
            "Computable FHIRPath" => col::FHIRPATH,
            "Computable - FHIRPath" => {
                variants.push("\"Computable - FHIRPath\" read as \"Computable FHIRPath\"".into());
                col::FHIRPATH
            }
            "Narrative" => col::NARRATIVE,
            "" if v2_blank && i < 6 => {
                [col::SORT, col::IDENTIFIER, col::NAME, col::V2_TYPE, col::MIN, col::MAX][i]
            }
            other => bail!("v2 column {other:?}"),
        };
        out[i] = Some(logical);
    }
    if v2_blank {
        variants.push("blank v2 column names read by position".into());
    }
    out[attr] = Some(col::ATTRIBUTE);
    let comments = comments_index(group);
    let mut fhir_mins = 0;
    for (i, h) in header.iter().enumerate().skip(attr + 1) {
        let n = norm(h);
        let logical = match n.as_str() {
            // The unnamed column right after the attribute holds proposed
            // extensions (`extension??-…`, `#ext-…#`).
            "" if i == attr + 1 => col::EXTENSION,
            "Data Type" => col::FHIR_TYPE,
            "Cardinality - Min" | "Cardinality - Minimum" => {
                fhir_mins += 1;
                col::FHIR_MIN
            }
            "Cardinality - Max" | "Cardinality - Maximum" => col::FHIR_MAX,
            "Data Type Mapping" => col::DT_MAP,
            _ if n.starts_with("Vocabulary Mapping") => col::VOCAB,
            "Assignment" => col::ASSIGNMENT,
            // DLD[Location-Discharge] and one PRT map name the assignment
            // column "Derived Mapping" (empty in both).
            "Derived Mapping" => {
                variants.push("\"Derived Mapping\" read as \"Assignment\"".into());
                col::ASSIGNMENT
            }
            "" if Some(i) == comments => col::COMMENTS,
            "" => continue,
            other => bail!("FHIR column {other:?}"),
        };
        out[i] = Some(logical);
    }
    if fhir_mins == 0 {
        bail!("no FHIR cardinality columns");
    }
    if !header.iter().any(|h| matches!(norm(h).as_str(), "Assignment" | "Derived Mapping")) {
        variants.push("no Assignment column".into());
    }
    Ok((out, variants))
}

fn concept_map_columns(header: &[String], group: &[String]) -> Result<(Columns, Vec<String>)> {
    let mut out = vec![None; header.len().max(group.len())];
    let mut variants = Vec::new();
    let comments = comments_index(group);
    let mut codes = 0;
    let mut systems = 0;
    let mut prev: Option<&'static str> = None;
    for (i, h) in header.iter().enumerate() {
        let n = norm(h);
        let logical = match n.as_str() {
            "Code" => {
                codes += 1;
                if codes == 1 {
                    col::CODE
                } else {
                    col::FHIR_CODE
                }
            }
            "Text" => col::TEXT,
            "Code System" => {
                systems += 1;
                if systems == 1 {
                    col::SYSTEM
                } else {
                    col::FHIR_SYSTEM
                }
            }
            "Computable ANTLR" => col::ANTLR,
            "Computable" => {
                variants.push("\"Computable\" read as \"Computable ANTLR\"".into());
                col::ANTLR
            }
            "Computable FHIRPath" => col::FHIRPATH,
            "Computable FHIRpath" => {
                variants.push("\"Computable FHIRpath\" read as \"Computable FHIRPath\"".into());
                col::FHIRPATH
            }
            "Narrative" => col::NARRATIVE,
            "Display" => col::DISPLAY,
            // The unnamed column after the FHIR code: in
            // PatientClass[EncounterClass] it holds the display.
            "" if prev == Some(col::FHIR_CODE) => col::UNNAMED,
            "" if Some(i) == comments => col::COMMENTS,
            "" => {
                prev = None;
                continue;
            }
            other => bail!("concept map column {other:?}"),
        };
        prev = Some(logical);
        out[i] = Some(logical);
    }
    if codes != 2 || systems != 2 {
        bail!("expected two Code and two Code System columns");
    }
    if !header.iter().any(|h| norm(h) == "Computable FHIRPath" || norm(h) == "Computable FHIRpath") {
        variants.push("no FHIRPath column".into());
    }
    if comments.is_none() {
        variants.push("no Comments column".into());
    }
    Ok((out, variants))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn map_names_come_from_the_file_name() {
        assert_eq!(
            map_name_from_file(MapKind::Segment, "HL7 Segment - FHIR R4_ PID[Patient] - PID.csv").as_deref(),
            Some("PID[Patient]")
        );
        assert_eq!(
            map_name_from_file(MapKind::Segment, "HL7 Segment - FHIR R4_ PR1[Procedure] - PR1[Procedure].csv")
                .as_deref(),
            Some("PR1[Procedure]")
        );
        assert_eq!(
            map_name_from_file(MapKind::Datatype, "HL7 Data Type - FHIR R4_ HD[MessageHeader.source-name] - Sheet1.csv")
                .as_deref(),
            Some("HD[MessageHeader.source-name]")
        );
        assert_eq!(
            map_name_from_file(MapKind::Vocab, "HL7 Concept Map_ ResultStatus[Non-Queries] - Sheet1.csv").as_deref(),
            Some("ResultStatus[Non-Queries]")
        );
        assert_eq!(
            map_name_from_file(MapKind::Message, "HL7 Message - FHIR R4_ ORU_R01 - Sheet1.csv").as_deref(),
            Some("ORU_R01")
        );
        assert_eq!(map_name_from_file(MapKind::Message, "filetourl.properties"), None);
    }

    const ROW_MAP_HEADER: &str = "HL7 v2,,,,,,Condition (IF True),,,HL7 FHIR,,,,,,,,,Comments\n\
        Sort Order,Identifier,Name,Data Type,Cardinality - Min,Cardinality - Max,Computable ANTLR,\
        Computable FHIRPath,Narrative,FHIR Attribute,,Data Type,Cardinality - Min,Cardinality - Max,\
        Data Type Mapping,\"Vocabulary Mapping\n(IS, ID, CE, CNE, CWE)\",Assignment,,\n";

    #[test]
    fn a_row_map_is_read_by_column_name() {
        let text = format!(
            "{ROW_MAP_HEADER}8,PID-8,Administrative Sex,CWE,0,1,,,,gender,,code,0,1,CWE[code],AdministrativeSex,,,note\n"
        );
        let sheet = parse_sheet(MapKind::Segment, "PID[Patient]", "x.csv", &text).unwrap();
        assert_eq!(sheet.rows.len(), 1);
        let row = &sheet.rows[0];
        // The header's quoted cell spans two lines: data starts on line 4.
        assert_eq!(row.line, 4);
        assert_eq!(row.get(col::IDENTIFIER), Some("PID-8"));
        assert_eq!(row.get(col::ATTRIBUTE), Some("gender"));
        assert_eq!(row.get(col::FHIR_TYPE), Some("code"));
        assert_eq!(row.get(col::V2_TYPE), Some("CWE"));
        assert_eq!(row.get(col::DT_MAP), Some("CWE[code]"));
        assert_eq!(row.get(col::VOCAB), Some("AdministrativeSex"));
        assert_eq!(row.get(col::COMMENTS), Some("note"));
        assert!(sheet.header_variants.is_empty());
    }

    #[test]
    fn lines_are_physical_lines_in_crlf_files_too() {
        let text = ROW_MAP_HEADER.replace('\n', "\r\n").replacen("Mapping\r\n(IS", "Mapping\n(IS", 1)
            + "1,PID-1,a,SI,0,1,,,,,,,,,,,,,\"two\r\nlines\"\r\n2,PID-2,b,CX,0,1,,,,identifier,,Identifier,0,1,CX[Identifier],,,,\r\n";
        let sheet = parse_sheet(MapKind::Segment, "PID[Patient]", "x.csv", &text).unwrap();
        assert_eq!(sheet.rows.iter().map(|r| r.line).collect::<Vec<_>>(), vec![4, 6]);
    }

    #[test]
    fn header_variants_are_read_through_aliases() {
        // ID[CodeableConcept-UniversalID]'s spelling.
        let text = "b,,,,,,Condition (IF True),,,HL7 FHIR,,,,,,,,,Comments\n\
            Sort Order,Identifier,Name,Data Type,Cardinality - Minimum,Cardinality - Maximum,Computable - ANTLR,\
            Computable - FHIRPath,Narrative,FHIR Attribute/ Data Type,,Data Type,Cardinality - Minimum,\
            Cardinality - Maximum,Data Type Mapping,Vocabulary Mapping,Assignment,,\n\
            1,ID.1,x,ST,0,1,IF ID.1 VALUED,,,coding.code,,code,0,1,,,,,\n";
        let sheet = parse_sheet(MapKind::Datatype, "ID[CodeableConcept-UniversalID]", "x.csv", text).unwrap();
        assert_eq!(sheet.rows[0].get(col::ANTLR), Some("IF ID.1 VALUED"));
        assert_eq!(sheet.rows[0].get(col::MIN), Some("0"));
        assert!(sheet.header_variants.len() >= 4, "{:?}", sheet.header_variants);

        // NM[Quantity] has no Assignment column at all.
        let text = "HL7 v2,,,,,,Condition (IF True),,,HL7 FHIR,,,,,,,,Comments\n\
            Sort Order,Identifier,Name,Data Type,Cardinality - Min,Cardinality - Max,Computable ANTLR,\
            Computable FHIRPath,Narrative,FHIR Attribute,,Data Type,Cardinality - Min,Cardinality - Max,\
            Data Type Mapping,Vocabulary Mapping,,\n\
            1,NM.1,x,NM,0,1,,,,value,,decimal,0,1,,,\n";
        let sheet = parse_sheet(MapKind::Datatype, "NM[Quantity]", "x.csv", text).unwrap();
        assert_eq!(sheet.rows[0].get(col::ATTRIBUTE), Some("value"));
        assert!(sheet.header_variants.contains(&"no Assignment column".to_string()));

        // AL1[AllergyIntolerance] leaves the v2 names blank.
        let text = ",,,,,,Condition (IF True),,,HL7 FHIR,,,,,,,,,Comments\n\
            ,,,,,,Computable ANTLR,Computable FHIRPath,Narrative,FHIR Attribute,,Data Type,\
            Cardinality - Min,Cardinality - Max,Data Type Mapping,Vocabulary Mapping,Assignment,,\n\
            3,AL1-3,Allergen,CWE,1,1,,,,code,,CodeableConcept,0,1,CWE[CodeableConcept],,,,\n";
        let sheet = parse_sheet(MapKind::Segment, "AL1[AllergyIntolerance]", "x.csv", text).unwrap();
        assert_eq!(sheet.rows[0].get(col::IDENTIFIER), Some("AL1-3"));
        assert_eq!(sheet.rows[0].get(col::V2_TYPE), Some("CWE"));
    }

    #[test]
    fn an_unknown_column_name_stops_the_import() {
        let text = "HL7 v2,,,,,,Condition (IF True),,,HL7 FHIR,,,,,,,,,Comments\n\
            Sort Order,Identifier,Label,Data Type,Cardinality - Min,Cardinality - Max,Computable ANTLR,\
            Computable FHIRPath,Narrative,FHIR Attribute,,Data Type,Cardinality - Min,Cardinality - Max,\
            Data Type Mapping,Vocabulary Mapping,Assignment,,\n";
        assert!(parse_sheet(MapKind::Segment, "X[Y]", "x.csv", text).is_err());
    }

    #[test]
    fn every_concept_map_layout_is_read() {
        for (header, group, row) in [
            // The common twelve-column layout.
            (
                "Code,Text,Code System,Computable ANTLR,Computable FHIRPath,Narrative,Code,,Display,Code System,,",
                "HL7 v2,,,Condition (IF True),,,HL7 FHIR,,,,,Comments",
                "F,Female,HL70001,,,,female,,Female,http://hl7.org/fhir/administrative-gender,,",
            ),
            // Nine columns, no unnamed one.
            (
                "Code,Text,Code System,Computable ANTLR,Computable FHIRpath,Narrative,Code,Display,Code System",
                "HL7 v2,,,Condition (IF TRUE),,,HL7 FHIR,,",
                "F,Female,HL70001,,,,female,Female,http://hl7.org/fhir/administrative-gender",
            ),
            // Eight columns, a single "Computable".
            (
                "Code,Text,Code System,Computable,Narrative,Code,Display,Code System",
                "HL7 v2,,,Condition (IF TRUE),,HL7 FHIR,,",
                "F,Female,HL70001,,,female,Female,http://hl7.org/fhir/administrative-gender",
            ),
        ] {
            let text = format!("{group}\n{header}\n{row}\n");
            let sheet = parse_sheet(MapKind::Vocab, "AdministrativeSex", "x.csv", &text).unwrap();
            let r = &sheet.rows[0];
            assert_eq!(r.get(col::CODE), Some("F"), "{header}");
            assert_eq!(r.get(col::SYSTEM), Some("HL70001"));
            assert_eq!(r.get(col::FHIR_CODE), Some("female"));
            assert_eq!(r.get(col::DISPLAY), Some("Female"));
            assert_eq!(r.get(col::FHIR_SYSTEM), Some("http://hl7.org/fhir/administrative-gender"));
        }
        // PatientClass[EncounterClass] puts the display in the unnamed column.
        let text = "HL7 v2,,,Condition (IF True),,,HL7 FHIR,,,,,Comments\n\
            Code,Text,Code System,Computable ANTLR,Computable FHIRPath,Narrative,Code,,Display,Code System,,\n\
            E,Emergency,HL70004,,,,EMER,emergency,,http://terminology.hl7.org/CodeSystem/v3-ActCode,,\n";
        let sheet = parse_sheet(MapKind::Vocab, "PatientClass[EncounterClass]", "x.csv", text).unwrap();
        assert_eq!(sheet.rows[0].get(col::UNNAMED), Some("emergency"));
        assert_eq!(sheet.rows[0].get(col::DISPLAY), None);
    }
}
