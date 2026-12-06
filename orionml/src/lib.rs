//! OrionML: Orion Markup Language.

pub fn greet(name: &str) -> String {
    format!("Hello, {name}! Welcome to OrionML.")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn greet_works() {
        assert_eq!(greet("world"), "Hello, world! Welcome to OrionML.");
    }
}