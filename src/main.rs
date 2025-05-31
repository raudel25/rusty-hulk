use rusty_hulk::hulk_parser;

fn main() {
    hulk_parser::parse_input("function rrtt(a) => 2+2; 2;  type a { w=0;}")
        .map(|node| println!("{:?}", node))
        .unwrap_or_else(|err| println!("Error: {}", err));
}
