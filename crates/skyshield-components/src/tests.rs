#[test]
fn bundled_font_contains_stats_reset_arrow() {
  let font = include_bytes!("../assets/neboshchyt/fonts/NeboshchytPixel-Regular.ttf");
  let table_count = usize::from(u16::from_be_bytes([font[4], font[5]]));
  let cmap = (0..table_count)
    .map(|index| 12 + index * 16)
    .find(|entry| font[*entry..*entry + 4] == *b"cmap")
    .map(|entry| {
      usize::try_from(u32::from_be_bytes(
        font[entry + 8..entry + 12].try_into().unwrap(),
      ))
      .unwrap()
    })
    .expect("bundled font has a cmap table");
  let subtable_count = usize::from(u16::from_be_bytes([font[cmap + 2], font[cmap + 3]]));
  let has_arrow = (0..subtable_count).any(|index| {
    let record = cmap + 4 + index * 8;
    let offset = usize::try_from(u32::from_be_bytes(
      font[record + 4..record + 8].try_into().unwrap(),
    ))
    .unwrap();
    let subtable = cmap + offset;
    let format = u16::from_be_bytes([font[subtable], font[subtable + 1]]);
    format == 4 && format_four_contains(font, subtable, 0x21BA)
  });
  assert!(
    has_arrow,
    "bundled font must map the stats reset arrow (U+21BA)"
  );
}

fn format_four_contains(font: &[u8], subtable: usize, codepoint: u16) -> bool {
  let segment_count = usize::from(u16::from_be_bytes([font[subtable + 6], font[subtable + 7]])) / 2;
  let ends = subtable + 14;
  let starts = ends + segment_count * 2 + 2;
  (0..segment_count).any(|index| {
    let end = u16::from_be_bytes([font[ends + index * 2], font[ends + index * 2 + 1]]);
    let start = u16::from_be_bytes([font[starts + index * 2], font[starts + index * 2 + 1]]);
    start <= codepoint && codepoint <= end && start != 0xFFFF
  })
}
