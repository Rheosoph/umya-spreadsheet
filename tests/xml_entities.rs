use std::io::Cursor;

#[test]
fn entity_references_survive_roundtrip() {
    let text = "a & b < c > d \" e ' f \u{2013} g";
    let mut book = umya_spreadsheet::new_file();
    let sheet = book.get_sheet_mut(&0).unwrap();
    sheet.get_cell_mut("A1").set_value(text);
    sheet.get_cell_mut("A2").set_formula("IF(A1<>\"&\",1,2)");
    sheet.get_comments_mut().push({
        let mut comment = umya_spreadsheet::Comment::default();
        comment.new_comment("B1");
        comment.set_author("me & you");
        comment
    });

    let mut buf = Vec::new();
    umya_spreadsheet::writer::xlsx::write_writer(&book, Cursor::new(&mut buf)).unwrap();
    let book = umya_spreadsheet::reader::xlsx::read_reader(Cursor::new(&buf), true).unwrap();
    let sheet = book.get_sheet(&0).unwrap();

    assert_eq!(sheet.get_cell("A1").unwrap().get_value(), text);
    assert_eq!(
        sheet.get_cell("A2").unwrap().get_formula(),
        "IF(A1<>\"&\",1,2)"
    );
    let comment = &sheet.get_comments()[0];
    assert_eq!(comment.get_author(), "me & you");
}
