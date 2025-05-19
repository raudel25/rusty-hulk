use rusty_hulk::hulk_parser;

fn main() {
    hulk_parser::parse_input("{1 + 2 * 3; {3+4;}+3; }")
        .map(|node| println!("{:?}", node))
        .unwrap_or_else(|err| println!("Error: {}", err));
}
