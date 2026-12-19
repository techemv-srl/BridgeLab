use memchr::{memchr, memchr2};

use super::delimiters::{is_header_type, Delimiters};
use super::message::*;

/// Default truncation threshold in bytes.
const DEFAULT_TRUNCATION_THRESHOLD: usize = 100;

/// Longest segment type kept for a line with no field separator.
const MAX_SEGMENT_TYPE_LEN: usize = 32;

/// MLLP framing: the start-block (VT) and end-block (FS) bytes.
pub(crate) fn is_frame_byte(b: u8) -> bool {
    matches!(b, 0x0B | 0x1C)
}

/// What a line may hold and still count as blank.
pub(crate) fn is_blank_byte(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | 0x0B | 0x0C | 0x1C)
}

/// Offset of the header: past a UTF-8 byte-order mark and any blank lines,
/// spaces or MLLP start byte before it.
pub fn message_start(data: &[u8]) -> usize {
    let mut i = if data.starts_with(b"\xEF\xBB\xBF") { 3 } else { 0 };
    while i < data.len() && (is_blank_byte(data[i]) || data[i] == b'\r' || data[i] == b'\n') {
        i += 1;
    }
    i
}

/// Streaming HL7 v2.x parser.
/// Uses memchr for SIMD-accelerated delimiter scanning.
/// Produces a flat index of byte-offsets into the raw buffer.
pub struct Hl7Lexer {
    truncation_threshold: usize,
}

impl Hl7Lexer {
    pub fn new() -> Self {
        Self {
            truncation_threshold: DEFAULT_TRUNCATION_THRESHOLD,
        }
    }

    pub fn with_truncation_threshold(mut self, threshold: usize) -> Self {
        self.truncation_threshold = threshold;
        self
    }

    /// Parse a raw HL7 message into an Hl7Message with indexed segments.
    ///
    /// What may come before the header is skipped rather than refused: a
    /// byte-order mark, blank lines or spaces (a paste, a Windows editor)
    /// and an MLLP start-block byte (a capture). Spans still index `data`
    /// as given, so offsets map straight back onto the text.
    pub fn parse(&self, data: Vec<u8>) -> Result<Hl7Message, String> {
        let start = message_start(&data);
        if data.len() - start < 8 {
            return Err("Message too short".to_string());
        }

        let delimiters = Delimiters::from_msh(&data[start..])?;

        let segments = self.index_segments(&data, start, &delimiters);

        let version = self.extract_msh_field(&data, &segments, &delimiters, 12)
            .unwrap_or_default();
        let message_type = self.extract_msh_field(&data, &segments, &delimiters, 9)
            .unwrap_or_default();

        Ok(Hl7Message {
            raw: data,
            delimiters,
            version,
            message_type,
            segments,
        })
    }

    /// Index `data` with the delimiters given, whatever its header
    /// declares, and also when it starts with no header: a part of a
    /// longer text read with the delimiters in force there (the
    /// anonymizer reads each message of a log with its own).
    pub(crate) fn parse_with_delimiters(&self, data: Vec<u8>, delimiters: Delimiters) -> Hl7Message {
        let segments = self.index_segments(&data, message_start(&data), &delimiters);
        let version = self.extract_msh_field(&data, &segments, &delimiters, 12).unwrap_or_default();
        let message_type = self.extract_msh_field(&data, &segments, &delimiters, 9).unwrap_or_default();
        Hl7Message { raw: data, delimiters, version, message_type, segments }
    }

    /// Index all segments in the message using SIMD-accelerated newline scanning.
    ///
    /// A line holding nothing but blanks or MLLP frame bytes is no segment
    /// (the editor keeps it as a line: navigation skips such lines the same
    /// way, see segment-lines.ts), and frame bytes around a segment are not
    /// part of it.
    fn index_segments(&self, data: &[u8], start: usize, delimiters: &Delimiters) -> Vec<SegmentIndex> {
        let mut segments = Vec::new();
        let mut offset = start;
        let mut seg_position = 0;

        while offset < data.len() {
            // Find end of segment (CR, LF, or CRLF)
            let line_end = self.find_segment_end(data, offset);
            let mut seg_start = offset;
            let mut seg_end = line_end;
            while seg_start < seg_end && is_frame_byte(data[seg_start]) {
                seg_start += 1;
            }
            while seg_end > seg_start && is_frame_byte(data[seg_end - 1]) {
                seg_end -= 1;
            }

            if !data[seg_start..seg_end].iter().all(|&b| is_blank_byte(b)) {
                let segment = self.index_one_segment(data, seg_start, seg_end, delimiters, seg_position);
                segments.push(segment);
                seg_position += 1;
            }

            // Skip past the line ending
            offset = self.skip_line_ending(data, line_end);
        }

        // The index lives as long as the message: no room kept for growth.
        segments.shrink_to_fit();
        segments
    }

    /// Find the end of the current segment (before CR/LF).
    ///
    /// One pass for either terminator: searching for CR and LF separately
    /// scans to the end of the buffer for the one a file never uses, which
    /// made CR-only and LF-only files quadratic in the segment count.
    fn find_segment_end(&self, data: &[u8], start: usize) -> usize {
        memchr2(b'\r', b'\n', &data[start..])
            .map(|p| start + p)
            .unwrap_or(data.len())
    }

    /// Skip past CR, LF, or CRLF at the given position.
    fn skip_line_ending(&self, data: &[u8], pos: usize) -> usize {
        if pos >= data.len() {
            return data.len();
        }
        if data[pos] == b'\r' {
            if pos + 1 < data.len() && data[pos + 1] == b'\n' {
                pos + 2
            } else {
                pos + 1
            }
        } else if data[pos] == b'\n' {
            pos + 1
        } else {
            pos + 1
        }
    }

    /// Index a single segment into fields, components, and subcomponents.
    fn index_one_segment(
        &self,
        data: &[u8],
        seg_start: usize,
        seg_end: usize,
        delimiters: &Delimiters,
        position: usize,
    ) -> SegmentIndex {
        let seg_bytes = &data[seg_start..seg_end];

        // The segment type is everything before the first field separator:
        // "PIDX|..." is a PIDX (reported as invalid), not a PID with an
        // odd first field. Capped, for a line of free text with no separator.
        let type_end = memchr(delimiters.field, seg_bytes).unwrap_or(seg_bytes.len()).min(MAX_SEGMENT_TYPE_LEN);
        let segment_type = String::from_utf8_lossy(&seg_bytes[..type_end]).to_string();

        // FHS and BHS carry the delimiters in fields 1 and 2 like MSH.
        let is_msh = is_header_type(segment_type.as_bytes()) && type_end == 3;

        // Find fields within segment
        let fields = self.index_fields(data, seg_start, seg_end, delimiters, is_msh);

        SegmentIndex {
            span: Span::new(seg_start, seg_end),
            segment_type,
            position,
            fields,
        }
    }

    /// Index fields within a segment using SIMD field separator scanning.
    fn index_fields(
        &self,
        data: &[u8],
        seg_start: usize,
        seg_end: usize,
        delimiters: &Delimiters,
        is_msh: bool,
    ) -> Vec<FieldIndex> {
        let mut fields = Vec::new();
        let seg_bytes = &data[seg_start..seg_end];

        if is_msh {
            // MSH special handling:
            // MSH-1 is the field separator itself (single char at position 3)
            // MSH-2 is the encoding characters (from position 4 to the next
            // field separator)
            if seg_bytes.len() > 3 {
                fields.push(FieldIndex {
                    span: Span::new(seg_start + 3, seg_start + 4),
                    position: 1,
                    repetitions: vec![RepetitionIndex {
                        span: Span::new(seg_start + 3, seg_start + 4),
                        components: vec![ComponentIndex {
                            span: Span::new(seg_start + 3, seg_start + 4),
                            subcomponents: Vec::new(),
                        }],
                    }],
                    is_truncated: false,
                });
            }
            if seg_bytes.len() > 4 {
                // MSH-2 runs to the next field separator: four characters,
                // or five from v2.7 on, whose fifth is the truncation
                // character (`^~\&#`). A cap at four dropped it.
                let actual_end = memchr(delimiters.field, &data[seg_start + 4..seg_end])
                    .map(|p| seg_start + 4 + p)
                    .unwrap_or(seg_end);
                fields.push(FieldIndex {
                    span: Span::new(seg_start + 4, actual_end),
                    position: 2,
                    repetitions: vec![RepetitionIndex {
                        span: Span::new(seg_start + 4, actual_end),
                        components: vec![ComponentIndex {
                            span: Span::new(seg_start + 4, actual_end),
                            subcomponents: Vec::new(),
                        }],
                    }],
                    is_truncated: false,
                });
            }
            // Parse remaining fields starting after MSH-2
            let remaining_start = if seg_bytes.len() > 8 {
                // Find the field separator after encoding chars
                memchr(delimiters.field, &data[seg_start + 4..seg_end])
                    .map(|p| seg_start + 4 + p + 1)
                    .unwrap_or(seg_end)
            } else {
                seg_end
            };
            self.parse_fields_from(data, remaining_start, seg_end, delimiters, 3, &mut fields);
        } else {
            // Non-MSH segments: skip past segment type and first field separator
            let field_start = memchr(delimiters.field, seg_bytes)
                .map(|p| seg_start + p + 1)
                .unwrap_or(seg_end);
            self.parse_fields_from(data, field_start, seg_end, delimiters, 1, &mut fields);
        }

        fields.shrink_to_fit();
        fields
    }

    /// Parse fields starting from a given offset, splitting by field separator.
    fn parse_fields_from(
        &self,
        data: &[u8],
        start: usize,
        end: usize,
        delimiters: &Delimiters,
        start_position: usize,
        fields: &mut Vec<FieldIndex>,
    ) {
        let mut offset = start;
        let mut position = start_position;

        while offset < end {
            let field_end = memchr(delimiters.field, &data[offset..end])
                .map(|p| offset + p)
                .unwrap_or(end);

            let span = Span::new(offset, field_end);
            let is_truncated = span.len() > self.truncation_threshold;

            let repetitions = self.index_repetitions(data, offset, field_end, delimiters);

            fields.push(FieldIndex {
                span,
                position,
                repetitions,
                is_truncated,
            });

            offset = field_end + 1;
            position += 1;
        }
    }

    /// Index repetitions within a field.
    fn index_repetitions(
        &self,
        data: &[u8],
        start: usize,
        end: usize,
        delimiters: &Delimiters,
    ) -> Vec<RepetitionIndex> {
        // Most fields have one repetition: one exact allocation, where a
        // vector grown by push holds room for four. Over the millions of
        // fields of a large file, that spare room was most of the index.
        if memchr(delimiters.repetition, &data[start..end]).is_none() {
            return vec![RepetitionIndex {
                span: Span::new(start, end),
                components: self.index_components(data, start, end, delimiters),
            }];
        }
        let mut reps = Vec::new();
        let mut offset = start;

        loop {
            let rep_end = memchr(delimiters.repetition, &data[offset..end])
                .map(|p| offset + p)
                .unwrap_or(end);

            let components = self.index_components(data, offset, rep_end, delimiters);
            reps.push(RepetitionIndex {
                span: Span::new(offset, rep_end),
                components,
            });

            if rep_end >= end {
                break;
            }
            offset = rep_end + 1;
        }

        reps.shrink_to_fit();
        reps
    }

    /// Index components within a repetition.
    fn index_components(
        &self,
        data: &[u8],
        start: usize,
        end: usize,
        delimiters: &Delimiters,
    ) -> Vec<ComponentIndex> {
        // One component, the common case: one exact allocation (see
        // index_repetitions).
        if memchr(delimiters.component, &data[start..end]).is_none() {
            return vec![ComponentIndex {
                span: Span::new(start, end),
                subcomponents: self.index_subcomponents(data, start, end, delimiters),
            }];
        }
        let mut comps = Vec::new();
        let mut offset = start;

        loop {
            let comp_end = memchr(delimiters.component, &data[offset..end])
                .map(|p| offset + p)
                .unwrap_or(end);

            let subcomponents = self.index_subcomponents(data, offset, comp_end, delimiters);
            comps.push(ComponentIndex {
                span: Span::new(offset, comp_end),
                subcomponents,
            });

            if comp_end >= end {
                break;
            }
            offset = comp_end + 1;
        }

        comps.shrink_to_fit();
        comps
    }

    /// Index subcomponents within a component.
    fn index_subcomponents(
        &self,
        data: &[u8],
        start: usize,
        end: usize,
        delimiters: &Delimiters,
    ) -> Vec<SubComponentIndex> {
        // Only kept when there are several: a component without a
        // subcomponent separator gets no allocation at all (clearing the
        // vector kept its room, 64 bytes for each component).
        if memchr(delimiters.subcomponent, &data[start..end]).is_none() {
            return Vec::new();
        }
        let mut subs = Vec::new();
        let mut offset = start;

        loop {
            let sub_end = memchr(delimiters.subcomponent, &data[offset..end])
                .map(|p| offset + p)
                .unwrap_or(end);

            subs.push(SubComponentIndex {
                span: Span::new(offset, sub_end),
            });

            if sub_end >= end {
                break;
            }
            offset = sub_end + 1;
        }

        subs.shrink_to_fit();
        subs
    }

    /// Extract a specific MSH field value as a string.
    fn extract_msh_field(
        &self,
        data: &[u8],
        segments: &[SegmentIndex],
        _delimiters: &Delimiters,
        field_position: usize,
    ) -> Option<String> {
        // The first MSH: a batch file opens with FHS/BHS.
        let msh = segments.iter().find(|s| s.segment_type == "MSH")?;
        let field = msh.fields.iter().find(|f| f.position == field_position)?;
        Some(field.span.as_str(data).to_string())
    }
}

impl Default for Hl7Lexer {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_adt_a01() -> Vec<u8> {
        b"MSH|^~\\&|SENDING|FACILITY|RECEIVING|FACILITY|20240101120000||ADT^A01|123456|P|2.5.1\rPID|||12345^^^MRN||Doe^John^A||19800101|M|||123 Main St^^City^ST^12345\rPV1||I|ICU^101^A".to_vec()
    }

    #[test]
    fn test_parse_basic_message() {
        let lexer = Hl7Lexer::new();
        let msg = lexer.parse(sample_adt_a01()).unwrap();
        assert_eq!(msg.segments.len(), 3);
        assert_eq!(msg.segments[0].segment_type, "MSH");
        assert_eq!(msg.segments[1].segment_type, "PID");
        assert_eq!(msg.segments[2].segment_type, "PV1");
    }

    #[test]
    fn test_msh_delimiters() {
        let lexer = Hl7Lexer::new();
        let msg = lexer.parse(sample_adt_a01()).unwrap();
        assert_eq!(msg.delimiters.field, b'|');
        assert_eq!(msg.delimiters.component, b'^');
    }

    /// v2.7 adds a fifth encoding character, the truncation character: it
    /// stays part of MSH-2, and MSH-3 still starts after it.
    #[test]
    fn msh2_keeps_the_truncation_character() {
        let msg = Hl7Lexer::new().parse(b"MSH|^~\\&#|LAB|HOSP\rPID|1".to_vec()).unwrap();
        let msh = &msg.segments[0];
        let field = |n: usize| msh.fields.iter().find(|f| f.position == n).unwrap().span.as_str(&msg.raw);
        assert_eq!(field(2), "^~\\&#");
        assert_eq!(field(3), "LAB");
        assert_eq!(field(4), "HOSP");
        let plain = Hl7Lexer::new().parse(b"MSH|^~\\&|LAB".to_vec()).unwrap();
        assert_eq!(plain.segments[0].fields[1].span.as_str(&plain.raw), "^~\\&");
    }

    #[test]
    fn test_version_detection() {
        let lexer = Hl7Lexer::new();
        let msg = lexer.parse(sample_adt_a01()).unwrap();
        assert_eq!(msg.version, "2.5.1");
    }

    #[test]
    fn test_message_type_detection() {
        let lexer = Hl7Lexer::new();
        let msg = lexer.parse(sample_adt_a01()).unwrap();
        assert_eq!(msg.message_type, "ADT^A01");
    }

    #[test]
    fn test_field_count() {
        let lexer = Hl7Lexer::new();
        let msg = lexer.parse(sample_adt_a01()).unwrap();
        // MSH has fields 1-12
        let msh = &msg.segments[0];
        assert!(msh.fields.len() >= 12, "MSH should have at least 12 fields, got {}", msh.fields.len());
    }

    #[test]
    fn test_component_parsing() {
        let lexer = Hl7Lexer::new();
        let msg = lexer.parse(sample_adt_a01()).unwrap();
        // PID-5 is "Doe^John^A" - has 3 components
        let pid = &msg.segments[1];
        let pid5 = pid.fields.iter().find(|f| f.position == 5).unwrap();
        assert_eq!(pid5.repetitions[0].components.len(), 3);
        assert_eq!(pid5.repetitions[0].components[0].span.as_str(&msg.raw), "Doe");
        assert_eq!(pid5.repetitions[0].components[1].span.as_str(&msg.raw), "John");
    }

    /// The index holds no spare room: vectors grown by push kept room for
    /// four entries where one was used, and an emptied subcomponent list
    /// kept its allocation. Over the two million fields of a 10 MB file of
    /// short segments, that was most of the parser's memory.
    #[test]
    fn the_index_holds_no_spare_room() {
        let data = b"MSH|^~\\&|A|B|C|D|20240101||ORU^R01|1|P|2.5\rOBX|1|NM|718-7^Hb^LN||13.5|g/dL|a&b~c^d&e~f\r".to_vec();
        let msg = Hl7Lexer::new().parse(data).unwrap();
        assert_eq!(msg.segments.capacity(), msg.segments.len());
        for seg in &msg.segments {
            assert_eq!(seg.fields.capacity(), seg.fields.len(), "{}", seg.segment_type);
            for f in &seg.fields {
                assert_eq!(f.repetitions.capacity(), f.repetitions.len(), "{}-{}", seg.segment_type, f.position);
                for r in &f.repetitions {
                    assert_eq!(r.components.capacity(), r.components.len());
                    for c in &r.components {
                        assert_eq!(c.subcomponents.capacity(), c.subcomponents.len());
                    }
                }
            }
        }
        // And the structure is as before: one subcomponent is none, two
        // are two; repetitions and components split as they did.
        let obx = &msg.segments[1];
        let value = obx.fields.iter().find(|f| f.position == 5).unwrap();
        assert_eq!(value.repetitions.len(), 1);
        assert_eq!(value.repetitions[0].components.len(), 1);
        assert!(value.repetitions[0].components[0].subcomponents.is_empty());
        let mixed = obx.fields.iter().find(|f| f.position == 7).unwrap();
        let text = |s: Span| s.as_str(&msg.raw).to_string();
        assert_eq!(mixed.repetitions.iter().map(|r| text(r.span)).collect::<Vec<_>>(), ["a&b", "c^d&e", "f"]);
        let subs = &mixed.repetitions[0].components[0].subcomponents;
        assert_eq!(subs.iter().map(|s| text(s.span)).collect::<Vec<_>>(), ["a", "b"]);
        let comps = &mixed.repetitions[1].components;
        assert_eq!(comps.iter().map(|c| text(c.span)).collect::<Vec<_>>(), ["c", "d&e"]);
        assert!(comps[0].subcomponents.is_empty());
        assert_eq!(comps[1].subcomponents.len(), 2);
    }

    #[test]
    fn test_truncation_flag() {
        let mut long_msg = b"MSH|^~\\&|SEND|FAC|RECV|FAC|20240101||ORU^R01|1|P|2.5\rOBX|1|ED|BASE64||".to_vec();
        long_msg.extend(vec![b'A'; 200]); // 200 bytes of base64
        let lexer = Hl7Lexer::new().with_truncation_threshold(100);
        let msg = lexer.parse(long_msg).unwrap();
        let obx = &msg.segments[1];
        let last_field = obx.fields.last().unwrap();
        assert!(last_field.is_truncated);
    }

    #[test]
    fn test_empty_fields() {
        let data = b"MSH|^~\\&|SEND||RECV||20240101||ADT^A01|1|P|2.5\r".to_vec();
        let lexer = Hl7Lexer::new();
        let msg = lexer.parse(data).unwrap();
        let msh = &msg.segments[0];
        // Field 4 (FACILITY) should be empty
        let field4 = msh.fields.iter().find(|f| f.position == 4).unwrap();
        assert!(field4.span.is_empty() || field4.span.as_str(&msg.raw).is_empty());
    }

    #[test]
    fn test_crlf_line_endings() {
        let data = b"MSH|^~\\&|S|F|R|F|20240101||ADT^A01|1|P|2.5\r\nPID|||123\r\nPV1||I".to_vec();
        let lexer = Hl7Lexer::new();
        let msg = lexer.parse(data).unwrap();
        assert_eq!(msg.segments.len(), 3);
    }

    #[test]
    fn leading_blanks_bom_and_mllp_framing_are_skipped() {
        let body = "MSH|^~\\&|S|F|R|F|20240101||ADT^A01|1|P|2.5\rPID|||123\rPV1||I";
        for prefix in ["\r\n", "\n\n  ", "  ", "\u{FEFF}", "\u{0B}", "\u{FEFF}\r\n\t"] {
            let msg = Hl7Lexer::new().parse(format!("{}{}\r\u{1C}\r", prefix, body).into_bytes()).unwrap();
            assert_eq!(msg.segments.len(), 3, "prefix {:?}", prefix);
            assert_eq!(msg.segments[0].segment_type, "MSH");
            assert_eq!(msg.version, "2.5");
            assert_eq!(msg.segments[2].span.as_str(&msg.raw), "PV1||I");
        }
        // End block glued to the last segment is not part of its value.
        let msg = Hl7Lexer::new().parse(format!("\u{0B}{}\u{1C}\r", body).into_bytes()).unwrap();
        assert_eq!(msg.segments[2].span.as_str(&msg.raw), "PV1||I");
    }

    #[test]
    fn blank_lines_between_segments_are_not_segments() {
        let data = b"MSH|^~\\&|S|F|R|F|20240101||ADT^A01|1|P|2.5\n\nPID|||123\n  \nPV1||I\n".to_vec();
        let msg = Hl7Lexer::new().parse(data).unwrap();
        let types: Vec<_> = msg.segments.iter().map(|s| s.segment_type.as_str()).collect();
        assert_eq!(types, ["MSH", "PID", "PV1"]);
        assert_eq!(msg.segments[2].position, 2);
    }

    #[test]
    fn segment_type_runs_to_the_field_separator() {
        let data = b"MSH|^~\\&|A|B|C|D|20240101||ADT^A01|1|P|2.5\rPIDX|1||1\rZZ|a\rOBX1|1|NM\rPV1".to_vec();
        let msg = Hl7Lexer::new().parse(data).unwrap();
        let types: Vec<_> = msg.segments.iter().map(|s| s.segment_type.as_str()).collect();
        assert_eq!(types, ["MSH", "PIDX", "ZZ", "OBX1", "PV1"]);
        assert_eq!(msg.segments[1].fields[0].span.as_str(&msg.raw), "1");
    }

    #[test]
    fn a_batch_file_opens_with_fhs_and_bhs() {
        let data = b"FHS|^~\\&|APP\rBHS|^~\\&|APP\rMSH|^~\\&|A|B|C|D|20240101||ORU^R01|1|P|2.4\rPID|1\rBTS|1\rFTS|1".to_vec();
        let msg = Hl7Lexer::new().parse(data).unwrap();
        assert_eq!(msg.version, "2.4");
        assert_eq!(msg.message_type, "ORU^R01");
        let fhs = &msg.segments[0];
        assert_eq!(fhs.segment_type, "FHS");
        assert_eq!(fhs.fields[1].span.as_str(&msg.raw), "^~\\&");
        assert_eq!(fhs.fields[2].position, 3);
        assert_eq!(fhs.fields[2].span.as_str(&msg.raw), "APP");
    }

    #[test]
    fn test_lf_line_endings() {
        let data = b"MSH|^~\\&|S|F|R|F|20240101||ADT^A01|1|P|2.5\nPID|||123\nPV1||I".to_vec();
        let lexer = Hl7Lexer::new();
        let msg = lexer.parse(data).unwrap();
        assert_eq!(msg.segments.len(), 3);
    }
}

#[cfg(test)]
mod bench_tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn test_large_message_performance() {
        let data = std::fs::read("../tests/fixtures/hl7/large_oru_with_base64.hl7")
            .expect("Failed to read large test file");
        let size_mb = data.len() as f64 / 1024.0 / 1024.0;
        println!("File size: {:.2} MB", size_mb);

        let lexer = Hl7Lexer::new().with_truncation_threshold(100);

        let start = Instant::now();
        let msg = lexer.parse(data).expect("Failed to parse");
        let parse_duration = start.elapsed();

        println!("Parse time: {:?}", parse_duration);
        println!("Segments: {}", msg.segments.len());

        let truncated_count: usize = msg.segments.iter()
            .flat_map(|s| &s.fields)
            .filter(|f| f.is_truncated)
            .count();
        println!("Truncated fields: {}", truncated_count);

        // Build truncated text
        let start2 = Instant::now();
        let truncated = crate::parser::truncation::build_truncated_text(&msg, 50);
        let trunc_duration = start2.elapsed();

        println!("Truncation time: {:?}", trunc_duration);
        println!("Truncated text size: {} bytes ({:.2} KB)", truncated.len(), truncated.len() as f64 / 1024.0);
        println!("Size reduction: {:.1}x", msg.raw.len() as f64 / truncated.len() as f64);

        // MUST be under 1 second total
        let total = parse_duration + trunc_duration;
        println!("TOTAL time: {:?}", total);
        assert!(total.as_secs_f64() < 1.0, "Total time exceeded 1 second: {:?}", total);
    }

    fn big_message(n: usize, eol: &str) -> Vec<u8> {
        let mut s = String::from("MSH|^~\\&|A|B|C|D|20240101||ORU^R01|1|P|2.5");
        s.push_str(eol);
        s.push_str("PID|1||12345^^^H^MR||Rossi^Mario");
        for i in 0..n {
            s.push_str(eol);
            s.push_str(&format!("OBX|{}|NM|X^Y||{}||||||F", i + 1, i));
        }
        s.push_str(eol);
        s.into_bytes()
    }

    #[test]
    fn large_cr_only_message_parses_in_linear_time() {
        // 50k segments joined by CR alone: a scan to the end of the buffer
        // per segment (the old two-memchr search) takes tens of seconds.
        let data = big_message(50_000, "\r");
        let start = std::time::Instant::now();
        let msg = Hl7Lexer::new().parse(data).unwrap();
        let elapsed = start.elapsed();
        assert_eq!(msg.segments.len(), 50_002);
        assert!(elapsed.as_secs_f64() < 5.0, "CR-only parse took {:?}", elapsed);

        let data = big_message(50_000, "\n");
        let start = std::time::Instant::now();
        let msg = Hl7Lexer::new().parse(data).unwrap();
        assert_eq!(msg.segments.len(), 50_002);
        assert!(start.elapsed().as_secs_f64() < 5.0, "LF-only parse took {:?}", start.elapsed());
    }

    #[test]
    fn cr_lf_and_crlf_give_the_same_segments() {
        let texts: Vec<Vec<String>> = ["\r", "\n", "\r\n"]
            .iter()
            .map(|eol| {
                let msg = Hl7Lexer::new().parse(big_message(3, eol)).unwrap();
                msg.segments
                    .iter()
                    .map(|s| s.span.as_str(&msg.raw).to_string())
                    .collect()
            })
            .collect();
        assert_eq!(texts[0].len(), 5);
        assert_eq!(texts[0], texts[1]);
        assert_eq!(texts[0], texts[2]);
    }
}
